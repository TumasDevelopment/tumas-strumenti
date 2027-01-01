use std::collections::VecDeque;
use std::fs;
use std::future::{Future, poll_fn};
use std::os::unix::fs::PermissionsExt;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, SystemTime};

use tumasd::{Autorizzatore, Errore, Esecutore, Notificatore, Programma, Scrittore, Servizio};

const MITTENTE: &str = ":1.42";
const OTTO_MITTENTI: [&str; 8] = [
    ":1.1", ":1.2", ":1.3", ":1.4", ":1.5", ":1.6", ":1.7", ":1.8",
];
const ATTESA: Duration = Duration::from_secs(5);
const STATO_COMPATIBILE: &str =
    r#"{"status":{"booted":{"incompatible":false},"staged":null,"rollback":null}}"#;
const STATO_INCOMPATIBILE: &str = r#"{"status":{"booted":{"incompatible":true},"staged":null}}"#;

type EsitoPolkit = anyhow::Result<bool>;

#[derive(Debug, PartialEq, Eq)]
enum Evento {
    Autorizza(String, String),
    Comando(Programma, Vec<String>),
    Legge(Programma, Vec<String>),
    Scrive(String, String, u32),
}

#[derive(Default)]
struct Registro {
    eventi: Vec<Evento>,
    esiti_auth: VecDeque<EsitoPolkit>,
    attese_auth: VecDeque<mpsc::Receiver<EsitoPolkit>>,
    comando_fallisce: bool,
    lettura_fallisce: bool,
    stato_bootc: Option<&'static str>,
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
        let attesa = {
            let mut registro = self.0.lock().unwrap();
            let evento = Evento::Autorizza(chiamante.into(), azione.into());
            registro.eventi.push(evento);
            match registro.attese_auth.pop_front() {
                Some(attesa) => attesa,
                None => return registro.esiti_auth.pop_front().unwrap_or(Ok(true)),
            }
        };
        // Il test ripolla esplicitamente il futuro dopo avere inviato l'esito.
        poll_fn(move |_| match attesa.try_recv() {
            Ok(esito) => Poll::Ready(esito),
            Err(mpsc::TryRecvError::Empty) => Poll::Pending,
            Err(mpsc::TryRecvError::Disconnected) => panic!("Esito polkit di prova mancante"),
        })
        .await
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

    fn leggi(&self, programma: Programma, argomenti: &[&str]) -> anyhow::Result<String> {
        let mut registro = self.0.lock().unwrap();
        registro.eventi.push(Evento::Legge(
            programma,
            argomenti.iter().map(|arg| (*arg).into()).collect(),
        ));
        anyhow::ensure!(!registro.lettura_fallisce, "lettura di prova fallita");
        Ok(registro.stato_bootc.unwrap_or(STATO_COMPATIBILE).into())
    }
}

impl Scrittore for Finti {
    fn scrivi(&self, percorso: &str, contenuto: &str, modo: u32) -> anyhow::Result<()> {
        let evento = Evento::Scrive(percorso.into(), contenuto.into(), modo);
        self.0.lock().unwrap().eventi.push(evento);
        Ok(())
    }
}

type Segnale = (u64, String, bool, String);

struct Notifica(mpsc::Sender<Segnale>);

impl Notificatore for Notifica {
    fn operazione_finita(&self, id: u64, operazione: &str, riuscita: bool, messaggio: &str) {
        let segnale = (id, operazione.into(), riuscita, messaggio.into());
        self.0.send(segnale).unwrap();
    }
}

fn prepara() -> (Servizio<Finti>, Finti, mpsc::Receiver<Segnale>) {
    let (tx, rx) = mpsc::channel();
    let finti = Finti::default();
    let servizio = Servizio::nuovo(finti.clone(), finti.clone(), finti.clone(), Notifica(tx));
    (servizio, finti, rx)
}

fn sonda<T>(futuro: Pin<&mut impl Future<Output = T>>) -> Poll<T> {
    futuro.poll(&mut Context::from_waker(Waker::noop()))
}

fn chiama<T>(futuro: impl Future<Output = T>) -> T {
    match sonda(pin!(futuro)) {
        Poll::Ready(esito) => esito,
        Poll::Pending => panic!("L'autorizzatore finto deve rispondere subito"),
    }
}

fn verifica_in_attesa<'a>(
    servizio: &'a Servizio<Finti>,
    finti: &Finti,
    mittente: &'a str,
) -> (
    mpsc::Sender<EsitoPolkit>,
    Pin<Box<impl Future<Output = Result<u64, Errore>> + 'a>>,
) {
    let (sblocca, attesa) = mpsc::channel();
    finti.0.lock().unwrap().attese_auth.push_back(attesa);
    let mut verifica = Box::pin(servizio.aggiorna(mittente));
    assert!(sonda(verifica.as_mut()).is_pending());
    (sblocca, verifica)
}

fn autorizzazione(azione: &str) -> Evento {
    Evento::Autorizza(MITTENTE.into(), format!("net.tumas.tumasd.{azione}"))
}

fn comando(programma: Programma, args: &[&str]) -> Evento {
    Evento::Comando(programma, args.iter().map(|arg| (*arg).into()).collect())
}

fn lettura_stato() -> Evento {
    Evento::Legge(Programma::Bootc, vec!["status".into(), "--json".into()])
}

fn successo(servizio: &Servizio<Finti>, rx: &mpsc::Receiver<Segnale>, id: u64, nome: &str) {
    let (id_segnale, operazione, riuscita, messaggio) = rx.recv_timeout(ATTESA).unwrap();
    assert_eq!(
        (id_segnale, operazione.as_str(), riuscita),
        (id, nome, true)
    );
    assert_eq!(messaggio, "La modifica sarà attiva dal prossimo riavvio.");
    assert_eq!(servizio.operazione_in_corso(), "");
}

#[test]
fn aggiornamento_e_ritorno_con_una_sola_operazione_alla_volta() {
    let (servizio, finti, rx) = prepara();
    let (sblocca, blocco) = mpsc::channel();
    finti.0.lock().unwrap().blocco = Some(blocco);
    assert_eq!(servizio.operazione_in_corso(), "");
    let id_aggiornamento = chiama(servizio.aggiorna(MITTENTE)).unwrap();
    assert_eq!(servizio.operazione_in_corso(), "aggiornamento");
    let invalida = chiama(servizio.imposta_tema_avvio(MITTENTE, "solarized", "auto"));
    assert!(matches!(invalida, Err(Errore::ArgomentiNonValidi(_))));
    let Err(Errore::OperazioneInCorso(msg)) = chiama(servizio.torna_indietro(MITTENTE)) else {
        panic!("Atteso errore OperazioneInCorso");
    };
    assert_eq!(msg, "Operazione già in corso: aggiornamento.");
    sblocca.send(()).unwrap();
    successo(&servizio, &rx, id_aggiornamento, "aggiornamento");
    let upgrade = comando(Programma::Bootc, &["upgrade"]);
    assert_eq!(
        finti.eventi(),
        [autorizzazione("aggiorna"), lettura_stato(), upgrade]
    );
    let id_ritorno = chiama(servizio.torna_indietro(MITTENTE)).unwrap();
    assert_eq!(id_ritorno, id_aggiornamento + 1);
    successo(
        &servizio,
        &rx,
        id_ritorno,
        "ritorno alla versione precedente",
    );
    let rollback = comando(Programma::Bootc, &["rollback"]);
    assert_eq!(
        finti.eventi(),
        [autorizzazione("torna-indietro"), lettura_stato(), rollback]
    );
}

#[test]
fn aggiorna_con_il_programma_indicato_dallo_stato_di_bootc() {
    for (stato, atteso) in [
        (Some(STATO_COMPATIBILE), Programma::Bootc),
        (Some(STATO_INCOMPATIBILE), Programma::RpmOstree),
        (
            Some(r#"{"status":{"booted":{"incompatible":false},"staged":{"incompatible":true}}}"#),
            Programma::RpmOstree,
        ),
        (
            Some(r#"{"status":{"booted":{"incompatible":true},"staged":{"incompatible":false}}}"#),
            Programma::RpmOstree,
        ),
        (
            Some(r#"{"status":{"rollback":{"incompatible":true}}}"#),
            Programma::Bootc,
        ),
        (
            Some(r#"{"status":{"booted":{},"staged":{}}}"#),
            Programma::RpmOstree,
        ),
        (
            Some(r#"{"status":{"booted":{"incompatible":false},"staged":{"incompatible":false}}}"#),
            Programma::RpmOstree,
        ),
        (Some(r#"{"status":{"booted":{}}}"#), Programma::Bootc),
        (
            Some(r#"{"status":{"booted":{"incompatible":false},"staged":"in attesa"}}"#),
            Programma::Bootc,
        ),
        (
            Some(r#"{"status":{"booted":{"incompatible":false},"staged":42}}"#),
            Programma::Bootc,
        ),
        (Some("testo non JSON"), Programma::Bootc),
        (None, Programma::Bootc),
        (Some("null"), Programma::Bootc),
        (Some("[]"), Programma::Bootc),
        (Some("42"), Programma::Bootc),
        (Some("{}"), Programma::Bootc),
        (
            Some(r#"{"status":{"booted":{"incompatible":"true"},"staged":null},"altro":true}"#),
            Programma::Bootc,
        ),
    ] {
        let (servizio, finti, rx) = prepara();
        {
            let mut registro = finti.0.lock().unwrap();
            registro.stato_bootc = stato;
            registro.lettura_fallisce = stato.is_none();
        }
        let id = chiama(servizio.aggiorna(MITTENTE)).unwrap();
        successo(&servizio, &rx, id, "aggiornamento");
        assert_eq!(
            finti.eventi(),
            [
                autorizzazione("aggiorna"),
                lettura_stato(),
                comando(atteso, &["upgrade"]),
            ],
            "Stato di prova: {stato:?}"
        );
    }
}

#[test]
fn torna_indietro_con_il_programma_indicato_dallo_stato_di_bootc() {
    let bootc = || comando(Programma::Bootc, &["rollback"]);
    let rpm_ostree = || comando(Programma::RpmOstree, &["rollback"]);
    let pulizia = || comando(Programma::RpmOstree, &["cleanup", "-p"]);
    let ritorno_preparato =
        r#"{"status":{"rollback":{"incompatible":false},"staged":null,"rollbackQueued":true}}"#;
    let modifiche_in_attesa =
        r#"{"status":{"rollback":{"incompatible":true},"staged":{},"rollbackQueued":false}}"#;
    for (stato, comandi, comando_fallisce) in [
        (Some(STATO_COMPATIBILE), vec![bootc()], false),
        (Some(ritorno_preparato), vec![rpm_ostree()], false),
        (
            Some(r#"{"status":{"rollback":{"incompatible":false},"rollbackQueued":true}}"#),
            vec![rpm_ostree()],
            false,
        ),
        (Some(ritorno_preparato), vec![rpm_ostree()], true),
        (
            Some(
                r#"{"status":{"rollback":{"incompatible":false},"staged":null,"rollbackQueued":false}}"#,
            ),
            vec![bootc()],
            false,
        ),
        (
            Some(
                r#"{"status":{"rollback":{"incompatible":false},"staged":null,"rollbackQueued":"true"}}"#,
            ),
            vec![bootc()],
            false,
        ),
        (
            Some(r#"{"status":{"rollback":null,"staged":null,"rollbackQueued":true}}"#),
            vec![bootc()],
            false,
        ),
        (
            Some(
                r#"{"status":{"booted":{"incompatible":true},"staged":{},"rollback":{"incompatible":false},"rollbackQueued":true}}"#,
            ),
            vec![bootc()],
            false,
        ),
        (
            Some(
                r#"{"status":{"rollback":{"incompatible":"true"},"staged":{},"rollbackQueued":false}}"#,
            ),
            vec![bootc()],
            false,
        ),
        (
            Some(r#"{"status":{"rollback":{},"staged":{}}}"#),
            vec![bootc()],
            false,
        ),
        (
            Some(
                r#"{"status":{"rollback":{"incompatible":true},"staged":null,"rollbackQueued":true}}"#,
            ),
            vec![rpm_ostree()],
            false,
        ),
        (
            Some(r#"{"status":{"rollback":{"incompatible":true}}}"#),
            vec![rpm_ostree()],
            false,
        ),
        (
            Some(
                r#"{"status":{"rollback":{"incompatible":true},"staged":"in attesa","rollbackQueued":false}}"#,
            ),
            vec![rpm_ostree()],
            false,
        ),
        (
            Some(modifiche_in_attesa),
            vec![pulizia(), rpm_ostree()],
            false,
        ),
        (
            Some(
                r#"{"status":{"rollback":{"incompatible":true},"staged":{},"rollbackQueued":true}}"#,
            ),
            vec![],
            false,
        ),
        (
            Some(r#"{"status":{"rollback":{"incompatible":true},"staged":{}}}"#),
            vec![],
            false,
        ),
        (
            Some(
                r#"{"status":{"rollback":{"incompatible":true},"staged":{},"rollbackQueued":"false"}}"#,
            ),
            vec![],
            false,
        ),
        (Some(modifiche_in_attesa), vec![pulizia()], true),
        (Some("testo non JSON"), vec![bootc()], false),
        (Some("null"), vec![bootc()], false),
        (None, vec![bootc()], false),
    ] {
        let (servizio, finti, rx) = prepara();
        {
            let mut registro = finti.0.lock().unwrap();
            registro.stato_bootc = stato;
            registro.lettura_fallisce = stato.is_none();
            registro.comando_fallisce = comando_fallisce;
        }
        let id = chiama(servizio.torna_indietro(MITTENTE)).unwrap();
        let riuscita_attesa = !comandi.is_empty() && !comando_fallisce;
        let (id_segnale, operazione, riuscita, messaggio) = rx.recv_timeout(ATTESA).unwrap();
        assert_eq!(
            (id_segnale, operazione.as_str(), riuscita),
            (id, "ritorno alla versione precedente", riuscita_attesa),
            "Stato di prova: {stato:?}, comando fallisce: {comando_fallisce}"
        );
        let messaggio_atteso = if riuscita_attesa {
            "La modifica sarà attiva dal prossimo riavvio."
        } else {
            "Ritorno alla versione precedente non riuscito. Dettagli nel registro di sistema: journalctl -u tumasd."
        };
        assert_eq!(messaggio, messaggio_atteso);
        assert_eq!(servizio.operazione_in_corso(), "");
        let mut attesi = vec![autorizzazione("torna-indietro"), lettura_stato()];
        attesi.extend(comandi);
        assert_eq!(
            finti.eventi(),
            attesi,
            "Stato di prova: {stato:?}, comando fallisce: {comando_fallisce}"
        );
    }
}

#[test]
fn errore_di_rpm_ostree_upgrade_notificato() {
    let (servizio, finti, rx) = prepara();
    {
        let mut registro = finti.0.lock().unwrap();
        registro.stato_bootc = Some(STATO_INCOMPATIBILE);
        registro.comando_fallisce = true;
    }
    let id = chiama(servizio.aggiorna(MITTENTE)).unwrap();
    let (id_segnale, operazione, riuscita, messaggio) = rx.recv_timeout(ATTESA).unwrap();
    assert_eq!(
        (id_segnale, operazione.as_str(), riuscita),
        (id, "aggiornamento", false)
    );
    assert_eq!(
        messaggio,
        "Aggiornamento non riuscito. Dettagli nel registro di sistema: journalctl -u tumasd."
    );
    assert_eq!(servizio.operazione_in_corso(), "");
    assert_eq!(
        finti.eventi(),
        [
            autorizzazione("aggiorna"),
            lettura_stato(),
            comando(Programma::RpmOstree, &["upgrade"]),
        ]
    );
}

#[test]
fn operazioni_accettate_hanno_id_crescenti_riportati_nei_segnali() {
    let (servizio, _, rx) = prepara();
    let primo = chiama(servizio.aggiorna(MITTENTE)).unwrap();
    successo(&servizio, &rx, primo, "aggiornamento");
    let secondo = chiama(servizio.aggiorna(MITTENTE)).unwrap();
    successo(&servizio, &rx, secondo, "aggiornamento");
    assert_eq!((primo, secondo), (1, 2));
}

#[test]
fn tutte_le_palette_e_varianti() {
    let (servizio, finti, rx) = prepara();
    for (palette, cartella, chiaro, scuro) in [
        ("tumas-it", "TumasIT", "tumas-it-chiaro", "tumas-it"),
        ("solarized", "Solarized", "solarized-chiaro", "solarized"),
        (
            "tumas-net",
            "TumasDevelopment",
            "tumas-net-chiaro",
            "tumas-net",
        ),
        (
            "tumas-org",
            "TumasFoundation",
            "tumas-org",
            "tumas-org-scuro",
        ),
    ] {
        for (variante, immagini, plymouth) in [
            ("chiaro", "accesso", chiaro),
            ("scuro", "accesso_dark", scuro),
        ] {
            let id = chiama(servizio.imposta_tema_avvio(MITTENTE, palette, variante)).unwrap();
            successo(&servizio, &rx, id, "tema di avvio");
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
                    "--delete-if-present=plymouth.splash=tumas-it-chiaro",
                    "--delete-if-present=plymouth.splash=solarized",
                    "--delete-if-present=plymouth.splash=solarized-chiaro",
                    "--delete-if-present=plymouth.splash=tumas-net",
                    "--delete-if-present=plymouth.splash=tumas-net-chiaro",
                    "--delete-if-present=plymouth.splash=tumas-org",
                    "--delete-if-present=plymouth.splash=tumas-org-scuro",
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
    let id = chiama(servizio.aggiorna(MITTENTE)).unwrap();
    assert_eq!(id, 1);
    successo(&servizio, &rx, id, "aggiornamento");
}

#[test]
fn verifica_lenta_non_blocca_un_altro_mittente_autorizzato() {
    let (servizio, finti, rx) = prepara();
    let (rispondi, verifica) = verifica_in_attesa(&servizio, &finti, MITTENTE);
    assert_eq!(servizio.operazione_in_corso(), "");

    let (sblocca, blocco) = mpsc::channel();
    finti.0.lock().unwrap().blocco = Some(blocco);
    let altro_mittente = ":1.43";
    let id = chiama(servizio.aggiorna(altro_mittente)).unwrap();
    assert_eq!(id, 1);
    assert_eq!(servizio.operazione_in_corso(), "aggiornamento");

    rispondi.send(Ok(true)).unwrap();
    assert!(matches!(
        chiama(verifica),
        Err(Errore::OperazioneInCorso(msg)) if msg == "Operazione già in corso: aggiornamento."
    ));
    sblocca.send(()).unwrap();
    successo(&servizio, &rx, id, "aggiornamento");
    assert_eq!(
        finti.eventi(),
        [
            autorizzazione("aggiorna"),
            Evento::Autorizza(altro_mittente.into(), "net.tumas.tumasd.aggiorna".into()),
            lettura_stato(),
            comando(Programma::Bootc, &["upgrade"]),
        ]
    );
    for mittente in [MITTENTE, altro_mittente] {
        let (_rispondi, _verifica) = verifica_in_attesa(&servizio, &finti, mittente);
    }
}

#[test]
fn una_sola_verifica_in_attesa_per_mittente() {
    let (servizio, finti, _rx) = prepara();
    let (rispondi, verifica) = verifica_in_attesa(&servizio, &finti, MITTENTE);
    assert!(matches!(
        chiama(servizio.torna_indietro(MITTENTE)),
        Err(Errore::OperazioneInCorso(msg)) if msg == "Troppe richieste in attesa."
    ));
    assert_eq!(finti.eventi(), [autorizzazione("aggiorna")]);

    rispondi.send(Ok(false)).unwrap();
    assert!(matches!(chiama(verifica), Err(Errore::NonAutorizzato(_))));
    let (_rispondi, _verifica) = verifica_in_attesa(&servizio, &finti, MITTENTE);
    assert_eq!(finti.eventi(), [autorizzazione("aggiorna")]);
}

#[test]
fn otto_verifiche_in_attesa_e_rilascio_su_annullamento() {
    let (servizio, finti, _rx) = prepara();
    let [(rispondi, verifica), _altre @ ..] =
        OTTO_MITTENTI.map(|mittente| verifica_in_attesa(&servizio, &finti, mittente));
    assert_eq!(finti.eventi().len(), 8);
    assert!(matches!(
        chiama(servizio.aggiorna(MITTENTE)),
        Err(Errore::OperazioneInCorso(msg)) if msg == "Troppe richieste in attesa."
    ));
    assert!(finti.eventi().is_empty());

    drop(verifica);
    assert!(rispondi.send(Ok(true)).is_err());
    let (rispondi, verifica) = verifica_in_attesa(&servizio, &finti, MITTENTE);
    rispondi.send(Ok(false)).unwrap();
    assert!(matches!(chiama(verifica), Err(Errore::NonAutorizzato(_))));
    let (_rispondi, _verifica) = verifica_in_attesa(&servizio, &finti, OTTO_MITTENTI[0]);
}

#[test]
fn diniego_ed_errore_restituiscono_i_posti_in_attesa() {
    let (servizio, finti, rx) = prepara();
    let mut verifiche: Vec<_> = OTTO_MITTENTI
        .iter()
        .map(|mittente| verifica_in_attesa(&servizio, &finti, mittente))
        .collect();
    let mut sostituzioni = Vec::new();
    for (esito, messaggio, mittente) in [
        (Ok(false), "Autorizzazione negata.", ":1.9"),
        (
            Err(anyhow::anyhow!("polkit non disponibile")),
            "Non è stato possibile verificare l'autorizzazione.",
            ":1.10",
        ),
    ] {
        let (rispondi, verifica) = verifiche.pop().unwrap();
        rispondi.send(esito).unwrap();
        assert!(matches!(
            chiama(verifica),
            Err(Errore::NonAutorizzato(msg)) if msg == messaggio
        ));
        sostituzioni.push(verifica_in_attesa(&servizio, &finti, mittente));
    }
    for (rispondi, verifica) in verifiche.into_iter().chain(sostituzioni) {
        rispondi.send(Ok(false)).unwrap();
        assert!(matches!(chiama(verifica), Err(Errore::NonAutorizzato(_))));
    }
    assert_eq!(servizio.operazione_in_corso(), "");
    assert!(rx.try_recv().is_err());
    let _verifiche = OTTO_MITTENTI.map(|mittente| verifica_in_attesa(&servizio, &finti, mittente));
}

#[test]
fn errore_del_comando_notificato_con_file_gia_scritto() {
    let (servizio, finti, rx) = prepara();
    finti.0.lock().unwrap().comando_fallisce = true;
    let id = chiama(servizio.imposta_tema_avvio(MITTENTE, "tumas-it", "chiaro")).unwrap();
    let (id_segnale, operazione, riuscita, messaggio) = rx.recv_timeout(ATTESA).unwrap();
    assert_eq!(
        (id_segnale, operazione.as_str(), riuscita),
        (id, "tema di avvio", false)
    );
    assert_eq!(
        messaggio,
        "Impostazione del tema di avvio non riuscita. Dettagli nel registro di sistema: journalctl -u tumasd."
    );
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

#[test]
fn comandi_librerie_usano_i_pacchetti_in_ordine_senza_doppioni() {
    let (servizio, finti, rx) = prepara();
    let compat = [
        "fuse",
        "fuse-libs",
        "libxcrypt-compat",
        "ncurses-compat-libs",
        "libnsl",
    ];
    let windows = ["winetricks", "cabextract"];
    let pacchetti = [compat.as_slice(), windows.as_slice()].concat();
    for (installa, gruppi, attesi) in [
        (true, &["compat"][..], compat.as_slice()),
        (
            false,
            &["python"][..],
            &["python3-pip", "pipx", "python3-tkinter"],
        ),
        (
            true,
            &["windows", "compat", "windows"][..],
            pacchetti.as_slice(),
        ),
        (
            false,
            &["windows", "compat", "windows"][..],
            pacchetti.as_slice(),
        ),
    ] {
        let gruppi: Vec<_> = gruppi.iter().map(|nome| (*nome).into()).collect();
        let (sblocca, blocco) = mpsc::channel();
        finti.0.lock().unwrap().blocco = Some(blocco);
        let (id, nome, mut argomenti) = if installa {
            (
                chiama(servizio.installa_librerie(MITTENTE, &gruppi)).unwrap(),
                "installazione delle librerie",
                vec!["install", "--idempotent", "--allow-inactive", "-y"],
            )
        } else {
            (
                chiama(servizio.rimuovi_librerie(MITTENTE, &gruppi)).unwrap(),
                "rimozione delle librerie",
                vec!["uninstall", "--idempotent", "-y"],
            )
        };
        assert_eq!(servizio.operazione_in_corso(), nome);
        let concorrente = chiama(servizio.aggiorna(MITTENTE));
        assert!(matches!(concorrente, Err(Errore::OperazioneInCorso(msg))
            if msg == format!("Operazione già in corso: {nome}.")));
        sblocca.send(()).unwrap();
        successo(&servizio, &rx, id, nome);
        argomenti.extend_from_slice(attesi);
        assert_eq!(
            finti.eventi(),
            [
                autorizzazione("librerie"),
                comando(Programma::RpmOstree, &argomenti)
            ]
        );
    }
}

#[test]
fn rifiuta_gruppi_non_validi_prima_di_polkit() {
    let (servizio, finti, rx) = prepara();
    for nomi in [
        &[][..],
        &["foo"],
        &["--opzione"],
        &["/percorso"],
        &["http://esempio.invalid"],
        &["gtk2 "],
        &["winetricks"],
        &["java", "foo"],
        &["compat"; 9],
    ] {
        let gruppi: Vec<_> = nomi.iter().map(|nome| (*nome).into()).collect();
        for esito in [
            chiama(servizio.installa_librerie(MITTENTE, &gruppi)),
            chiama(servizio.rimuovi_librerie(MITTENTE, &gruppi)),
        ] {
            assert!(
                matches!(esito, Err(Errore::ArgomentiNonValidi(msg))
                if msg == "Gruppi di librerie non validi."),
                "{nomi:?}"
            );
        }
        assert!(finti.eventi().is_empty());
        assert!(rx.try_recv().is_err());
    }
}

#[test]
fn segnala_il_fallimento_dei_comandi_librerie() {
    let (servizio, finti, rx) = prepara();
    finti.0.lock().unwrap().comando_fallisce = true;
    let gruppi = ["gtk2".into()];
    for installa in [true, false] {
        let (esito, nome, errore) = if installa {
            (
                chiama(servizio.installa_librerie(MITTENTE, &gruppi)),
                "installazione delle librerie",
                "Installazione delle librerie non riuscita.",
            )
        } else {
            (
                chiama(servizio.rimuovi_librerie(MITTENTE, &gruppi)),
                "rimozione delle librerie",
                "Rimozione delle librerie non riuscita.",
            )
        };
        let id = esito.unwrap();
        assert_eq!(
            rx.recv_timeout(ATTESA).unwrap(),
            (
                id,
                nome.into(),
                false,
                format!("{errore} Dettagli nel registro di sistema: journalctl -u tumasd.")
            )
        );
    }
}

#[test]
fn senza_autorizzazione_non_esegue_comandi_librerie() {
    let (servizio, finti, rx) = prepara();
    finti.0.lock().unwrap().esiti_auth = [Ok(false), Ok(false)].into();
    let gruppi = ["gtk2".into()];
    for installa in [true, false] {
        let esito = if installa {
            chiama(servizio.installa_librerie(MITTENTE, &gruppi))
        } else {
            chiama(servizio.rimuovi_librerie(MITTENTE, &gruppi))
        };
        assert!(
            matches!(esito, Err(Errore::NonAutorizzato(msg)) if msg == "Autorizzazione negata.")
        );
        assert_eq!(finti.eventi(), [autorizzazione("librerie")]);
        assert!(rx.try_recv().is_err());
    }
}
