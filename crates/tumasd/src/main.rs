use std::collections::HashMap;
use std::path::Path;
use std::process::{Child, Command, ExitCode, ExitStatus, Stdio};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use tumasd::{Autorizzatore, Errore, Esecutore, Notificatore, Programma, Scrittore, Servizio};
use zbus::blocking::{Connection, MessageIterator, connection::Builder};
use zbus::{message::Header, object_server::SignalEmitter, zvariant::Value};

const NOME: &str = "net.tumas.Tumasd1";
const OGGETTO: &str = "/net/tumas/Tumasd1";
type EsitoPolkit = (bool, bool, HashMap<String, String>);

#[derive(Clone)]
struct Bus(Weak<Connection>);

impl Autorizzatore for Bus {
    async fn autorizza(&self, chiamante: &str, azione: &str) -> anyhow::Result<bool> {
        anyhow::ensure!(!chiamante.is_empty(), "Mittente D-Bus mancante");
        let connessione = self.0.upgrade().context("Connessione D-Bus chiusa")?;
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
            let connessione = self.0.upgrade().context("Connessione D-Bus chiusa")?;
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
        let mut figlio = Command::new(percorso)
            .args(argomenti)
            .env_clear()
            .env("PATH", "/usr/bin:/usr/sbin")
            .env("LANG", "C.UTF-8")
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

fn servi() -> anyhow::Result<()> {
    let connessione = Builder::address("unix:path=/var/run/dbus/system_bus_socket")?
        .method_timeout(Duration::from_secs(600))
        .build()
        .context("Impossibile connettersi al bus D-Bus di sistema")?;
    let connessione = Arc::new(connessione);
    let bus = Bus(Arc::downgrade(&connessione));
    let servizio = Servizio::nuovo(bus.clone(), Sistema, Sistema, bus);
    let oggetti = connessione.object_server();
    oggetti.at(OGGETTO, Interfaccia(servizio))?;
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
}
