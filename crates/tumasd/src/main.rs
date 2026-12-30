use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
use std::sync::{Arc, OnceLock, Weak, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, bail, ensure};
use tumasd::{Autorizzatore, Errore, Esecutore, Notificatore, Programma, Scrittore, Servizio};
use zbus::blocking::{Connection, MessageIterator, connection::Builder};
use zbus::{message::Header, object_server::SignalEmitter, zvariant::Value};

const NOME: &str = "net.tumas.Tumasd1";
const OGGETTO: &str = "/net/tumas/Tumasd1";
type EsitoPolkit = (bool, bool, HashMap<String, String>);

#[derive(Clone)]
struct Bus(Arc<OnceLock<Weak<Connection>>>);

impl Bus {
    fn connessione(&self) -> anyhow::Result<Arc<Connection>> {
        self.0
            .get()
            .and_then(Weak::upgrade)
            .context("Connessione D-Bus chiusa")
    }
}

impl Autorizzatore for Bus {
    async fn autorizza(&self, chiamante: &str, azione: &str) -> anyhow::Result<bool> {
        anyhow::ensure!(!chiamante.is_empty(), "Mittente D-Bus mancante");
        let connessione = self.connessione()?;
        let soggetto = (
            "system-bus-name",
            HashMap::from([("name", Value::from(chiamante))]),
        );
        let risposta = connessione
            .inner()
            .call_method(
                Some("org.freedesktop.PolicyKit1"),
                "/org/freedesktop/PolicyKit1/Authority",
                Some("org.freedesktop.PolicyKit1.Authority"),
                "CheckAuthorization",
                &(soggetto, azione, HashMap::<&str, &str>::new(), 1_u32, ""),
            )
            .await?;
        let ((autorizzato, _, _),): (EsitoPolkit,) = risposta.body().deserialize()?;
        Ok(autorizzato)
    }
}

impl Notificatore for Bus {
    fn operazione_finita(&self, id: u64, operazione: &str, riuscita: bool, messaggio: &str) {
        let invia = || -> anyhow::Result<()> {
            let connessione = self.connessione()?;
            let esito = (id, operazione, riuscita, messaggio);
            connessione.emit_signal(None::<&str>, OGGETTO, NOME, "OperazioneFinita", &esito)?;
            Ok(())
        };
        if let Err(errore) = invia() {
            eprintln!("Impossibile inviare il segnale OperazioneFinita: {errore:#}");
        }
    }
}

struct Interfaccia(Servizio<Bus>);

fn mittente<'a>(header: &'a Header<'_>) -> &'a str {
    header.sender().map_or("", |nome| nome.as_str())
}

#[zbus::interface(name = "net.tumas.Tumasd1")]
impl Interfaccia {
    #[zbus(name = "Aggiorna")]
    async fn aggiorna(&self, #[zbus(header)] header: Header<'_>) -> Result<u64, Errore> {
        self.0.aggiorna(mittente(&header)).await
    }

    #[zbus(name = "TornaIndietro")]
    async fn torna_indietro(&self, #[zbus(header)] header: Header<'_>) -> Result<u64, Errore> {
        self.0.torna_indietro(mittente(&header)).await
    }

    #[zbus(name = "ImpostaTemaAvvio")]
    async fn imposta_tema_avvio(
        &self,
        palette: &str,
        variante: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<u64, Errore> {
        self.0
            .imposta_tema_avvio(mittente(&header), palette, variante)
            .await
    }

    #[zbus(name = "InstallaLibrerie")]
    async fn installa_librerie(
        &self,
        gruppi: Vec<String>,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<u64, Errore> {
        self.0.installa_librerie(mittente(&header), &gruppi).await
    }

    #[zbus(name = "RimuoviLibrerie")]
    async fn rimuovi_librerie(
        &self,
        gruppi: Vec<String>,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<u64, Errore> {
        self.0.rimuovi_librerie(mittente(&header), &gruppi).await
    }

    #[zbus(name = "OperazioneInCorso")]
    fn operazione_in_corso(&self) -> &str {
        self.0.operazione_in_corso()
    }

    #[zbus(signal, name = "OperazioneFinita")]
    async fn operazione_finita(
        emettitore: &SignalEmitter<'_>,
        id: u64,
        operazione: &str,
        riuscita: bool,
        messaggio: &str,
    ) -> zbus::Result<()>;
}

struct Sistema;

impl Esecutore for Sistema {
    fn esegui(&self, programma: Programma, argomenti: &[&str]) -> anyhow::Result<()> {
        let percorso = programma.percorso();
        let mut figlio = comando(percorso, argomenti)
            .stdout(Stdio::null())
            .spawn()
            .with_context(|| format!("Impossibile eseguire {percorso}"))?;
        let esito = attendi_figlio(&mut figlio, percorso, programma.tempo_massimo(argomenti))?;
        anyhow::ensure!(
            esito.success(),
            "{percorso} terminato con esito negativo ({esito})"
        );
        Ok(())
    }

    fn leggi(&self, programma: Programma, argomenti: &[&str]) -> anyhow::Result<String> {
        leggi_comando(
            programma.percorso(),
            argomenti,
            programma.tempo_massimo(argomenti),
        )
    }
}

fn comando(percorso: &str, argomenti: &[&str]) -> Command {
    let mut comando = Command::new(percorso);
    comando
        .args(argomenti)
        .env_clear()
        .env("PATH", "/usr/bin:/usr/sbin")
        .env("LANG", "C.UTF-8");
    comando
}

fn leggi_comando(
    percorso: &str,
    argomenti: &[&str],
    tempo_massimo: Duration,
) -> anyhow::Result<String> {
    const LIMITE: usize = 1024 * 1024;
    let mut figlio = comando(percorso, argomenti)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .with_context(|| format!("Impossibile eseguire {percorso}"))?;

    let uscita = figlio.stdout.take().expect("Tubo di uscita mancante");
    let (invia, ricevi) = mpsc::channel();
    if let Err(errore) = thread::Builder::new().spawn(move || {
        let mut byte = Vec::new();
        // Il byte in più serve a distinguere il limite esatto da un'uscita più lunga.
        // Il tubo si chiude subito dopo la lettura, anche se il figlio scrive ancora.
        let risultato = uscita.take((LIMITE + 1) as u64).read_to_end(&mut byte);
        let _ = invia.send(risultato.map(|_| byte));
    }) {
        let _ = figlio.kill();
        let _ = figlio.wait();
        return Err(errore).with_context(|| format!("Impossibile leggere l'uscita di {percorso}"));
    }

    let inizio = Instant::now();
    let esito = attendi_figlio(&mut figlio, percorso, tempo_massimo)?;
    let byte = match ricevi.recv_timeout(tempo_massimo.saturating_sub(inizio.elapsed())) {
        Ok(risultato) => {
            risultato.with_context(|| format!("Impossibile leggere l'uscita di {percorso}"))?
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            bail!("Impossibile leggere l'uscita di {percorso}")
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            bail!(
                "La lettura dell'uscita di {percorso} ha superato il tempo massimo di {}.",
                formatta_durata(tempo_massimo)
            )
        }
    };
    ensure!(
        byte.len() <= LIMITE,
        "L'uscita di {percorso} supera il limite di 1 MiB"
    );
    let testo = String::from_utf8(byte)
        .with_context(|| format!("L'uscita di {percorso} non è UTF-8 valida"))?;
    ensure!(
        esito.success(),
        "{percorso} terminato con esito negativo ({esito})"
    );
    Ok(testo)
}

fn formatta_durata(durata: Duration) -> String {
    let secondi_totali = durata.as_secs();
    let minuti = secondi_totali / 60;
    let secondi = secondi_totali % 60;
    let testo_minuti = match minuti {
        0 => return "meno di un minuto".into(),
        1 => "1 minuto".into(),
        _ => format!("{minuti} minuti"),
    };

    match secondi {
        0 => testo_minuti,
        1 => format!("{testo_minuti} e 1 secondo"),
        _ => format!("{testo_minuti} e {secondi} secondi"),
    }
}

fn attendi_figlio(
    figlio: &mut Child,
    percorso: &str,
    tempo_massimo: Duration,
) -> anyhow::Result<ExitStatus> {
    let inizio = Instant::now();
    loop {
        if let Some(esito) = figlio
            .try_wait()
            .with_context(|| format!("Impossibile attendere {percorso}"))?
        {
            return Ok(esito);
        }

        let rimanente = tempo_massimo.saturating_sub(inizio.elapsed());
        if rimanente.is_zero() {
            figlio
                .kill()
                .with_context(|| format!("Impossibile terminare {percorso} alla scadenza"))?;
            figlio
                .wait()
                .with_context(|| format!("Impossibile raccogliere {percorso} dopo la scadenza"))?;
            bail!(
                "Il comando {percorso} ha superato il tempo massimo di {} ed è stato terminato.",
                formatta_durata(tempo_massimo)
            );
        }
        thread::sleep(rimanente.min(Duration::from_millis(100)));
    }
}

impl Scrittore for Sistema {
    fn scrivi(&self, percorso: &str, contenuto: &str, modo: u32) -> anyhow::Result<()> {
        tumasd::scrivi_atomicamente(Path::new(percorso), contenuto, modo)?;
        Ok(())
    }
}

fn prepara_connessione(builder: Builder<'_>) -> anyhow::Result<Arc<Connection>> {
    let riferimento = Arc::new(OnceLock::new());
    let bus = Bus(Arc::clone(&riferimento));
    let servizio = Servizio::nuovo(bus.clone(), Sistema, Sistema, bus);
    // L'interfaccia deve ascoltare prima che build avvii la lettura del socket.
    let connessione = builder
        .method_timeout(Duration::from_secs(600))
        .serve_at(OGGETTO, Interfaccia(servizio))?
        .build()
        .context("Impossibile connettersi al bus D-Bus di sistema")?;
    let connessione = Arc::new(connessione);
    riferimento
        .set(Arc::downgrade(&connessione))
        .expect("Connessione D-Bus già inizializzata");
    Ok(connessione)
}

fn servi() -> anyhow::Result<()> {
    let connessione = prepara_connessione(Builder::address(
        "unix:path=/var/run/dbus/system_bus_socket",
    )?)?;
    // Il bus consegna la richiesta in attesa appena acquisiamo il nome.
    connessione.request_name(NOME)?;
    for messaggio in MessageIterator::from(connessione.as_ref()) {
        messaggio.context("Errore di ricezione sul bus D-Bus di sistema")?;
    }
    bail!("Connessione al bus D-Bus di sistema chiusa")
}

fn main() -> ExitCode {
    if let Err(errore) = servi() {
        eprintln!("tumasd: {errore:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    use zbus::Message;
    use zbus::message::Type;
    use zbus::zvariant::{BE, LE, serialized};

    fn leggi_messaggio(bus: &mut impl Read) -> anyhow::Result<serialized::Data<'static, 'static>> {
        let mut byte = vec![0; 16];
        bus.read_exact(&mut byte)?;
        let endian = match byte[0] {
            b'l' => LE,
            b'B' => BE,
            altro => bail!("Ordine dei byte D-Bus non valido: {altro}"),
        };
        let lunghezza = |inizio| {
            let campo = byte[inizio..inizio + 4].try_into().unwrap();
            match endian {
                LE => u32::from_le_bytes(campo) as usize,
                BE => u32::from_be_bytes(campo) as usize,
            }
        };
        let totale = (16 + lunghezza(12)).next_multiple_of(8) + lunghezza(4);
        ensure!(totale <= 4096, "Messaggio D-Bus di prova troppo lungo");
        byte.resize(totale, 0);
        bus.read_exact(&mut byte[16..])?;
        Ok(serialized::Data::new(
            byte,
            serialized::Context::new_dbus(endian, 0),
        ))
    }

    fn chiamata_da_bus(metodo: &str) -> Message {
        Message::method_call(OGGETTO, metodo)
            .unwrap()
            .interface(NOME)
            .unwrap()
            .sender(":1.2")
            .unwrap()
            .destination(":1.1")
            .unwrap()
            .build(&())
            .unwrap()
    }

    #[test]
    fn risponde_alla_chiamata_ricevuta_durante_avvio() {
        let scadenza = Duration::from_secs(3);
        let (client, server) = UnixStream::pair().unwrap();
        server.set_read_timeout(Some(scadenza)).unwrap();
        server.set_write_timeout(Some(scadenza)).unwrap();
        let (pronta, attendi_connessione) = mpsc::channel();

        let finto_bus = thread::spawn(move || {
            let mut bus = BufReader::new(server);
            let mut zero = [1];
            bus.read_exact(&mut zero).unwrap();
            assert_eq!(zero, [0]);
            let mut riga = String::new();
            bus.read_line(&mut riga).unwrap();
            assert!(riga.starts_with("AUTH EXTERNAL ") && riga.ends_with("\r\n"));
            bus.get_mut()
                .write_all(b"OK 1234567890abcdef1234567890abcdef\r\n")
                .unwrap();
            for attesa in ["NEGOTIATE_UNIX_FD\r\n", "BEGIN\r\n"] {
                riga.clear();
                bus.read_line(&mut riga).unwrap();
                assert_eq!(riga, attesa);
            }

            let hello = leggi_messaggio(&mut bus).unwrap();
            let (header, _): (Header<'_>, _) = hello.deserialize().unwrap();
            assert_eq!(header.member().unwrap().as_str(), "Hello");
            let risposta_hello = Message::method_return(&header)
                .unwrap()
                .build(&":1.1")
                .unwrap();
            let in_corso = chiamata_da_bus("OperazioneInCorso");
            bus.get_mut().write_all(b"AGREE_UNIX_FD\r\n").unwrap();
            let messaggi = [risposta_hello.data().bytes(), in_corso.data().bytes()].concat();
            assert_eq!(bus.get_mut().write(&messaggi).unwrap(), messaggi.len());

            let risposta = leggi_messaggio(&mut bus)
                .expect("Manca la risposta a OperazioneInCorso durante l'avvio");
            let (header, fine_header): (Header<'_>, _) = risposta.deserialize().unwrap();
            assert_eq!(header.message_type(), Type::MethodReturn);
            assert_eq!(
                header.reply_serial(),
                Some(in_corso.primary_header().serial_num())
            );
            let corpo = risposta.slice(fine_header.next_multiple_of(8)..);
            assert_eq!(corpo.deserialize::<&str>().unwrap().0, "");

            attendi_connessione.recv_timeout(scadenza).unwrap();
            let aggiorna = chiamata_da_bus("Aggiorna");
            bus.get_mut().write_all(aggiorna.data().bytes()).unwrap();
            let verifica = leggi_messaggio(&mut bus).expect("Manca la richiesta a polkit");
            let (header, _): (Header<'_>, _) = verifica.deserialize().unwrap();
            assert_eq!(header.member().unwrap().as_str(), "CheckAuthorization");
            let negata: EsitoPolkit = (false, false, HashMap::new());
            let risposta_polkit = Message::method_return(&header)
                .unwrap()
                .build(&(negata,))
                .unwrap();
            bus.get_mut()
                .write_all(risposta_polkit.data().bytes())
                .unwrap();

            let risposta = leggi_messaggio(&mut bus).expect("Manca la risposta ad Aggiorna");
            let (header, fine_header): (Header<'_>, _) = risposta.deserialize().unwrap();
            assert_eq!(header.message_type(), Type::Error);
            assert_eq!(
                header.reply_serial(),
                Some(aggiorna.primary_header().serial_num())
            );
            assert_eq!(
                header.error_name().unwrap().as_str(),
                "net.tumas.Tumasd1.Error.NonAutorizzato"
            );
            let corpo = risposta.slice(fine_header.next_multiple_of(8)..);
            assert_eq!(
                corpo.deserialize::<&str>().unwrap().0,
                "Autorizzazione negata."
            );
        });

        #[expect(
            deprecated,
            reason = "La prova usa uno UnixStream standard con async-io"
        )]
        let _connessione = prepara_connessione(Builder::unix_stream(client)).unwrap();
        pronta.send(()).unwrap();
        finto_bus.join().unwrap();
    }

    #[test]
    fn formatta_la_durata_in_minuti() {
        for (durata, testo_atteso) in [
            (Duration::from_secs(45 * 60), "45 minuti"),
            (Duration::from_secs(10 * 60), "10 minuti"),
            (Duration::from_secs(60), "1 minuto"),
            (Duration::from_secs(61), "1 minuto e 1 secondo"),
            (Duration::from_secs(90), "1 minuto e 30 secondi"),
            (Duration::from_millis(100), "meno di un minuto"),
            (Duration::ZERO, "meno di un minuto"),
        ] {
            assert_eq!(formatta_durata(durata), testo_atteso);
        }
    }

    #[test]
    fn termina_e_raccoglie_il_figlio_alla_scadenza() {
        let percorso = "/bin/sleep";
        let mut figlio = Command::new(percorso).arg("3").spawn().unwrap();
        let processo = Path::new("/proc").join(figlio.id().to_string());
        let inizio = Instant::now();
        let risultato = attendi_figlio(&mut figlio, percorso, Duration::from_millis(100));
        let durata = inizio.elapsed();
        let ancora_presente = processo.exists();
        if ancora_presente {
            let _ = figlio.kill();
            figlio.wait().unwrap();
        }

        assert_eq!(
            risultato.unwrap_err().to_string(),
            "Il comando /bin/sleep ha superato il tempo massimo di meno di un minuto ed è stato terminato."
        );
        assert!(durata < Duration::from_secs(2));
        assert!(!ancora_presente);
    }

    #[test]
    fn restituisce_il_successo_del_figlio_rapido() {
        let percorso = "/bin/true";
        let mut figlio = Command::new(percorso).spawn().unwrap();
        let esito = attendi_figlio(&mut figlio, percorso, Duration::from_secs(3)).unwrap();
        assert!(esito.success());
    }

    #[test]
    fn conserva_il_ritorno_a_capo_finale() {
        let testo = leggi_comando("/bin/echo", &["prova"], Duration::from_secs(3)).unwrap();
        assert_eq!(testo, "prova\n");
    }

    #[test]
    fn segnala_un_esito_negativo() {
        let errore = leggi_comando("/bin/false", &[], Duration::from_secs(3)).unwrap_err();
        assert!(errore.to_string().contains("esito negativo"));
    }

    #[test]
    fn legge_un_uscita_piu_grande_del_tubo() {
        let testo = leggi_comando("/bin/seq", &["1", "30000"], Duration::from_secs(3)).unwrap();
        let atteso: String = (1..=30000).map(|numero| format!("{numero}\n")).collect();
        assert_eq!(testo, atteso);
    }

    #[test]
    fn segnala_un_uscita_oltre_il_limite() {
        let errore =
            leggi_comando("/bin/seq", &["1", "1000000"], Duration::from_secs(3)).unwrap_err();
        assert!(errore.to_string().contains("1 MiB"));
    }

    #[test]
    fn segnala_un_uscita_non_utf8() {
        use std::io::Write;

        let percorso = format!("/tmp/tumasd-{}-uscita-non-utf8", std::process::id());
        let scrittura = std::fs::File::create_new(&percorso)
            .unwrap()
            .write_all(&[0xFF]);
        let risultato = leggi_comando("/bin/cat", &[&percorso], Duration::from_secs(3));
        std::fs::remove_file(percorso).unwrap();
        scrittura.unwrap();
        assert!(risultato.unwrap_err().to_string().contains("UTF-8"));
    }

    #[test]
    fn interrompe_la_lettura_alla_scadenza() {
        let inizio = Instant::now();
        let errore = leggi_comando("/bin/sleep", &["3"], Duration::from_millis(100)).unwrap_err();
        assert!(inizio.elapsed() < Duration::from_secs(2));
        assert!(errore.to_string().contains("tempo massimo"));
    }
}
