use std::fs;
use std::future::Future;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, SystemTime};

use tumasd::{Autorizzatore, Errore, Esecutore, Notificatore, Programma, Scrittore, Servizio};

const MITTENTE: &str = ":1.42";
const ATTESA: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq, Eq)]
enum Evento {
    Autorizza(String, String),
    Comando(Programma, Vec<String>),
    Scrive(String, String, u32),
}

#[derive(Default)]
struct Registro {
    eventi: Vec<Evento>,
    esiti_auth: std::collections::VecDeque<anyhow::Result<bool>>,
    comando_fallisce: bool,
    blocco: Option<mpsc::Receiver<()>>,
}

#[derive(Clone, Default)]
struct Finti(Arc<Mutex<Registro>>);

impl Finti {
    fn eventi(&self) -> Vec<Evento> {
        std::mem::take(&mut self.0.lock().unwrap().eventi)
    }
}

impl Autorizzatore for Finti {
    async fn autorizza(&self, chiamante: &str, azione: &str) -> anyhow::Result<bool> {
        let mut registro = self.0.lock().unwrap();
        let evento = Evento::Autorizza(chiamante.into(), azione.into());
        registro.eventi.push(evento);
        registro.esiti_auth.pop_front().unwrap_or(Ok(true))
    }
}

impl Esecutore for Finti {
    fn esegui(&self, programma: Programma, argomenti: &[&str]) -> anyhow::Result<()> {
        let (blocco, fallisce) = {
            let mut registro = self.0.lock().unwrap();
            registro.eventi.push(comando(programma, argomenti));
            (registro.blocco.take(), registro.comando_fallisce)
        };
        if let Some(blocco) = blocco {
            blocco.recv_timeout(ATTESA)?;
        }
        anyhow::ensure!(!fallisce, "comando di prova fallito");
        Ok(())
    }
}

impl Scrittore for Finti {
    fn scrivi(&self, percorso: &str, contenuto: &str, modo: u32) -> anyhow::Result<()> {
        let evento = Evento::Scrive(percorso.into(), contenuto.into(), modo);
        self.0.lock().unwrap().eventi.push(evento);
        Ok(())
    }
}

type Segnale = (String, bool, String);

struct Notifica(mpsc::Sender<Segnale>);

impl Notificatore for Notifica {
    fn operazione_finita(&self, operazione: &str, riuscita: bool, messaggio: &str) {
        let segnale = (operazione.into(), riuscita, messaggio.into());
        self.0.send(segnale).unwrap();
    }
}

fn prepara() -> (Servizio<Finti>, Finti, mpsc::Receiver<Segnale>) {
    let (tx, rx) = mpsc::channel();
    let finti = Finti::default();
    let servizio = Servizio::nuovo(finti.clone(), finti.clone(), finti.clone(), Notifica(tx));
    (servizio, finti, rx)
}

fn chiama<T>(futuro: impl Future<Output = T>) -> T {
    match std::pin::pin!(futuro).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(esito) => esito,
        Poll::Pending => panic!("L'autorizzatore finto deve rispondere subito"),
    }
}

fn autorizzazione(azione: &str) -> Evento {
    Evento::Autorizza(MITTENTE.into(), format!("net.tumas.tumasd.{azione}"))
}

fn comando(programma: Programma, args: &[&str]) -> Evento {
    Evento::Comando(programma, args.iter().map(|arg| (*arg).into()).collect())
}

fn successo(servizio: &Servizio<Finti>, rx: &mpsc::Receiver<Segnale>, nome: &str) {
    let (operazione, riuscita, messaggio) = rx.recv_timeout(ATTESA).unwrap();
    assert_eq!((operazione.as_str(), riuscita), (nome, true));
    assert!(messaggio.contains("prossimo riavvio"));
    assert_eq!(servizio.operazione_in_corso(), "");
}

#[test]
fn aggiornamento_e_ritorno_con_una_sola_operazione_alla_volta() {
    let (servizio, finti, rx) = prepara();
    let (sblocca, blocco) = mpsc::channel();
    finti.0.lock().unwrap().blocco = Some(blocco);
    assert_eq!(servizio.operazione_in_corso(), "");
    chiama(servizio.aggiorna(MITTENTE)).unwrap();
    assert_eq!(servizio.operazione_in_corso(), "aggiornamento");
    let invalida = chiama(servizio.imposta_tema_avvio(MITTENTE, "solarized", "auto"));
    assert!(matches!(invalida, Err(Errore::ArgomentiNonValidi(_))));
    let Err(Errore::OperazioneInCorso(msg)) = chiama(servizio.torna_indietro(MITTENTE)) else {
        panic!("Atteso errore OperazioneInCorso");
    };
    assert_eq!(msg, "Operazione già in corso: aggiornamento.");
    sblocca.send(()).unwrap();
    successo(&servizio, &rx, "aggiornamento");
    let upgrade = comando(Programma::Bootc, &["upgrade"]);
    assert_eq!(finti.eventi(), [autorizzazione("aggiorna"), upgrade]);
    chiama(servizio.torna_indietro(MITTENTE)).unwrap();
    successo(&servizio, &rx, "ritorno alla versione precedente");
    let rollback = comando(Programma::Bootc, &["rollback"]);
    assert_eq!(finti.eventi(), [autorizzazione("torna-indietro"), rollback]);
}

#[test]
fn tutte_le_palette_e_varianti() {
    let (servizio, finti, rx) = prepara();
    for (palette, cartella, chiaro, scuro) in [
        ("tumas-it", "TumasIT", "tumas-it", "tumas-it"),
        ("solarized", "Solarized", "solarized-chiaro", "solarized"),
        ("tumas-net", "TumasDevelopment", "tumas-net", "tumas-net"),
        ("tumas-org", "TumasFoundation", "tumas-org", "tumas-org"),
    ] {
        for (variante, immagini, plymouth) in [
            ("chiaro", "images", chiaro),
            ("scuro", "images_dark", scuro),
        ] {
            chiama(servizio.imposta_tema_avvio(MITTENTE, palette, variante)).unwrap();
            successo(&servizio, &rx, "tema di avvio");
            let uri = format!(
                "file:///usr/share/wallpapers/{cartella}/contents/{immagini}/3840x2160.png"
            );
            let file = format!(
                "[Greeter]\nWallpaperPlugin=org.kde.image\n\n[Greeter][Wallpaper][org.kde.image][General]\nImage={uri}\nPreviewImage={uri}\n"
            );
            let scrittura = Evento::Scrive(
                "/etc/plasmalogin.conf.d/50-tumas-palette.conf".into(),
                file,
                0o644,
            );
            let kargs = comando(
                Programma::RpmOstree,
                &[
                    "kargs",
                    "--delete-if-present=plymouth.splash=tumas-it",
                    "--delete-if-present=plymouth.splash=solarized",
                    "--delete-if-present=plymouth.splash=solarized-chiaro",
                    "--delete-if-present=plymouth.splash=tumas-net",
                    "--delete-if-present=plymouth.splash=tumas-org",
                    &format!("--append=plymouth.splash={plymouth}"),
                ],
            );
            assert_eq!(
                finti.eventi(),
                [autorizzazione("tema-avvio"), scrittura, kargs]
            );
        }
    }
}

#[test]
fn rifiuti_e_errore_polkit_lasciano_lo_stato_libero() {
    let (servizio, finti, rx) = prepara();
    for (palette, variante) in [("../tumas-it", "chiaro"), ("solarized", "auto")] {
        let esito = chiama(servizio.imposta_tema_avvio(MITTENTE, palette, variante));
        assert!(matches!(esito, Err(Errore::ArgomentiNonValidi(_))));
    }
    assert!(finti.eventi().is_empty());
    finti.0.lock().unwrap().esiti_auth =
        [Ok(false), Err(anyhow::anyhow!("polkit non disponibile"))].into();
    for atteso in [
        "Autorizzazione negata.",
        "Non è stato possibile verificare l'autorizzazione.",
    ] {
        let esito = chiama(servizio.imposta_tema_avvio(MITTENTE, "solarized", "chiaro"));
        assert!(matches!(esito, Err(Errore::NonAutorizzato(msg)) if msg == atteso));
        assert_eq!(servizio.operazione_in_corso(), "");
        assert_eq!(finti.eventi(), [autorizzazione("tema-avvio")]);
    }
    assert!(rx.try_recv().is_err());
    chiama(servizio.aggiorna(MITTENTE)).unwrap();
    successo(&servizio, &rx, "aggiornamento");
}

#[test]
fn errore_del_comando_notificato_con_file_gia_scritto() {
    let (servizio, finti, rx) = prepara();
    finti.0.lock().unwrap().comando_fallisce = true;
    chiama(servizio.imposta_tema_avvio(MITTENTE, "tumas-it", "chiaro")).unwrap();
    let (operazione, riuscita, messaggio) = rx.recv_timeout(ATTESA).unwrap();
    assert_eq!((operazione.as_str(), riuscita), ("tema di avvio", false));
    assert!(messaggio.contains("resta modificato"));
    assert!(messaggio.contains("comando di prova fallito"));
    assert_eq!(servizio.operazione_in_corso(), "");
    let eventi = finti.eventi();
    assert!(matches!(eventi[1], Evento::Scrive(..)));
    assert!(matches!(
        eventi[2],
        Evento::Comando(Programma::RpmOstree, _)
    ));
}

#[test]
fn scrittura_atomica_sostituisce_e_rimuove_i_temporanei() {
    let nonce = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let cartella = std::env::temp_dir().join(format!("tumasd-{}-{nonce}", std::process::id()));
    fs::create_dir(&cartella).unwrap();
    let percorso = cartella.join("50-tumas-palette.conf");
    fs::write(&percorso, "precedente").unwrap();
    tumasd::scrivi_atomicamente(&percorso, "nuovo\n", 0o644).unwrap();
    assert_eq!(fs::read_to_string(&percorso).unwrap(), "nuovo\n");
    let modo = fs::metadata(&percorso).unwrap().permissions().mode();
    assert_eq!(modo & 0o777, 0o644);
    assert_eq!(fs::read_dir(&cartella).unwrap().count(), 1);
    fs::remove_dir_all(cartella).unwrap();
}

#[test]
fn sorgenti_di_produzione_senza_shell_o_ambiente() {
    let sorgenti = [
        include_str!("../src/lib.rs"),
        include_str!("../src/main.rs"),
        include_str!("../src/operazioni.rs"),
    ]
    .join("\n");
    for vietato in [
        "std::env",
        "Command::new(\"sh\")",
        "Command::new(\"bash\")",
        "sh -c",
        "bash -c",
    ] {
        assert!(!sorgenti.contains(vietato), "{vietato}");
    }
    for percorso in ["/usr/bin/bootc", "/usr/bin/rpm-ostree"] {
        assert!(sorgenti.contains(percorso), "{percorso}");
    }
}
