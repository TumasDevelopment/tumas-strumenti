use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Arc, Weak};
use std::time::Duration;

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
        let esito = Command::new(percorso)
            .args(argomenti)
            .stdout(Stdio::null())
            .status()
            .with_context(|| format!("Impossibile eseguire {percorso}"))?;
        anyhow::ensure!(
            esito.success(),
            "{percorso} terminato con esito negativo ({esito})"
        );
        Ok(())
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
