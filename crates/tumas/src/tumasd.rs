use std::{io::ErrorKind, sync::mpsc, thread, time::Duration};

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use zbus::{
    DBusError, Error, Message,
    blocking::{Proxy, connection::Builder, proxy::SignalIterator},
    zvariant::DynamicType,
};

use crate::lingua::{testo, testo_statico};

const NOME: &str = "net.tumas.Tumasd1";
const OGGETTO: &str = "/net/tumas/Tumasd1";
const TEMPO_MASSIMO: Duration = Duration::from_secs(600);
const TEMPO_ATTESA_SEGNALE: Duration = Duration::from_secs(50 * 60);

fn tempo_scaduto() -> &'static str {
    testo_statico!(
        "Tempo scaduto in attesa di tumasd. Riprova.",
        "Timed out waiting for tumasd. Try again."
    )
}

fn non_raggiungibile() -> &'static str {
    testo_statico!(
        "Impossibile contattare tumasd. Verifica che il servizio sia installato e attivo.",
        "Cannot contact tumasd. Check that the service is installed and running."
    )
}

fn iscrizione_mancante() -> &'static str {
    testo_statico!(
        "Errore di tumasd: iscrizione al segnale mancante",
        "tumasd error: missing signal subscription"
    )
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct EsitoOperazione {
    id: u64,
    operazione: String,
    riuscita: bool,
    messaggio: String,
}

impl EsitoOperazione {
    fn da_segnale(segnale: Message) -> Result<Self> {
        let (id, operazione, riuscita, messaggio) =
            segnale.body().deserialize().map_err(traduci_errore)?;
        Ok(Self {
            id,
            operazione,
            riuscita,
            messaggio,
        })
    }
}

pub(crate) trait ClientTumasd {
    fn iscrivi_operazione_finita(&mut self) -> Result<()>;
    fn aggiorna(&mut self) -> Result<u64>;
    fn torna_indietro(&mut self) -> Result<u64>;
    fn imposta_tema_avvio(&mut self, palette: &str, variante: &str) -> Result<u64>;
    fn installa_librerie(&mut self, gruppi: &[&str]) -> Result<u64>;
    fn rimuovi_librerie(&mut self, gruppi: &[&str]) -> Result<u64>;
    fn attendi_operazione_finita(&mut self, id: u64, operazione: &str) -> Result<EsitoOperazione>;
}

pub(crate) fn esegui_aggiorna(
    client: &mut impl ClientTumasd,
    leggi_stato: impl Fn() -> Result<Option<String>>,
) -> Result<&'static str> {
    let prima = leggi_stato();
    let preparato = testo_statico!(
        "Aggiornamento preparato. Sarà attivo dal prossimo riavvio.",
        "Update prepared. It will take effect after the next reboot."
    );
    esegui_operazione(client, "aggiornamento", ClientTumasd::aggiorna, preparato)?;
    let dopo = leggi_stato();

    Ok(match (prima, dopo) {
        (Ok(Some(prima)), Ok(Some(dopo))) if prima == dopo => testo_statico!(
            "Nessun aggiornamento nuovo. Le modifiche già preparate saranno attive dal prossimo riavvio.",
            "No new update. The changes already prepared will take effect after the next reboot."
        ),
        (Ok(_), Ok(None)) => testo_statico!(
            "Il sistema è già aggiornato.",
            "The system is already up to date."
        ),
        _ => preparato,
    })
}

pub(crate) fn esegui_torna_indietro(
    client: &mut impl ClientTumasd,
    leggi_stato: impl Fn() -> Result<bool>,
) -> Result<&'static str> {
    let preparato = esegui_operazione(
        client,
        "ritorno alla versione precedente",
        ClientTumasd::torna_indietro,
        testo_statico!(
            "Ritorno alla versione precedente preparato. Sarà attivo dal prossimo riavvio.",
            "Rollback to the previous version prepared. It will take effect after the next reboot."
        ),
    )?;

    Ok(if matches!(leggi_stato(), Ok(true)) {
        testo_statico!(
            "La versione in uso adesso partirà anche ai prossimi riavvii.",
            "The version in use now will also start after the next reboots."
        )
    } else {
        preparato
    })
}

pub(crate) fn esegui_operazione<C: ClientTumasd>(
    client: &mut C,
    operazione: &str,
    chiama: impl FnOnce(&mut C) -> Result<u64>,
    successo: &'static str,
) -> Result<&'static str> {
    esegui_operazione_con_consiglio(client, operazione, chiama, successo, None)
}

pub(crate) fn esegui_operazione_con_consiglio<C: ClientTumasd>(
    client: &mut C,
    operazione: &str,
    chiama: impl FnOnce(&mut C) -> Result<u64>,
    successo: &'static str,
    consiglio: Option<&str>,
) -> Result<&'static str> {
    client.iscrivi_operazione_finita()?;
    let id = chiama(client)?;
    let esito = client.attendi_operazione_finita(id, operazione)?;
    if !esito.riuscita {
        if let Some(consiglio) = consiglio {
            bail!("{}\n{consiglio}", esito.messaggio);
        }
        bail!("{}", esito.messaggio);
    }
    Ok(successo)
}

#[derive(Default)]
pub(crate) struct ClientDbus {
    iscrizione: Option<(Proxy<'static>, SignalIterator<'static>)>,
}

impl ClientDbus {
    fn chiama(&self, metodo: &str, argomenti: &(impl Serialize + DynamicType)) -> Result<u64> {
        let (proxy, _) = self.iscrizione.as_ref().with_context(iscrizione_mancante)?;
        proxy.call(metodo, argomenti).map_err(traduci_errore)
    }
}

impl ClientTumasd for ClientDbus {
    fn iscrivi_operazione_finita(&mut self) -> Result<()> {
        let connessione = Builder::system()
            .map_err(traduci_errore)?
            .method_timeout(TEMPO_MASSIMO)
            .build()
            .map_err(traduci_errore)?;
        let proxy = Proxy::new_owned(connessione, NOME, OGGETTO, NOME).map_err(traduci_errore)?;
        // zbus registra l'ascolto e accoda i segnali anche mentre il metodo è in corso.
        let segnali = proxy
            .receive_signal("OperazioneFinita")
            .map_err(traduci_errore)?;
        self.iscrizione = Some((proxy, segnali));
        Ok(())
    }

    fn aggiorna(&mut self) -> Result<u64> {
        self.chiama("Aggiorna", &())
    }

    fn torna_indietro(&mut self) -> Result<u64> {
        self.chiama("TornaIndietro", &())
    }

    fn imposta_tema_avvio(&mut self, palette: &str, variante: &str) -> Result<u64> {
        self.chiama("ImpostaTemaAvvio", &(palette, variante))
    }

    fn installa_librerie(&mut self, gruppi: &[&str]) -> Result<u64> {
        self.chiama("InstallaLibrerie", &(gruppi.to_vec(),))
    }

    fn rimuovi_librerie(&mut self, gruppi: &[&str]) -> Result<u64> {
        self.chiama("RimuoviLibrerie", &(gruppi.to_vec(),))
    }

    fn attendi_operazione_finita(&mut self, id: u64, _operazione: &str) -> Result<EsitoOperazione> {
        let (proxy, segnali) = self.iscrizione.take().with_context(iscrizione_mancante)?;
        let (invia, ricevi) = mpsc::channel();
        thread::Builder::new()
            .spawn(move || {
                let eventi = segnali.map(EsitoOperazione::da_segnale);
                let esito =
                    scegli_esito(eventi, id).unwrap_or_else(|| Err(anyhow!(non_raggiungibile())));
                let _ = invia.send(esito);
            })
            .with_context(|| {
                testo_statico!(
                    "Errore di tumasd: impossibile avviare l'ascolto del segnale",
                    "tumasd error: cannot start listening for the signal"
                )
            })?;

        match ricevi.recv_timeout(TEMPO_ATTESA_SEGNALE) {
            Ok(esito) => esito,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // La chiusura sblocca il thread se è ancora in attesa di un segnale.
                let _ = proxy.connection().clone().close();
                bail!(tempo_scaduto());
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => bail!(non_raggiungibile()),
        }
    }
}

fn scegli_esito(
    eventi: impl IntoIterator<Item = Result<EsitoOperazione>>,
    id: u64,
) -> Option<Result<EsitoOperazione>> {
    eventi.into_iter().find(|esito| match esito {
        Ok(esito) => esito.id == id,
        Err(_) => true,
    })
}

fn traduci_errore(errore: Error) -> anyhow::Error {
    match errore {
        Error::MethodError(nome, messaggio, _) => {
            traduci_risposta(nome.as_str(), messaggio.as_deref())
        }
        Error::FDO(errore) => traduci_risposta(errore.name().as_str(), errore.description()),
        Error::InputOutput(errore) if errore.kind() == ErrorKind::TimedOut => {
            anyhow!(tempo_scaduto())
        }
        Error::Address(_) | Error::Connection(..) | Error::Handshake(_) | Error::InputOutput(_) => {
            anyhow!(non_raggiungibile())
        }
        altro => anyhow!(testo!("Errore di tumasd: {}", "tumasd error: {}", altro)),
    }
}

fn traduci_risposta(nome: &str, messaggio: Option<&str>) -> anyhow::Error {
    if nome == "net.tumas.Tumasd1.Error.NonAutorizzato"
        && messaggio == Some("Autorizzazione negata.")
    {
        return anyhow!(testo_statico!(
            "Autorizzazione negata.",
            "Authorization denied."
        ));
    }
    let prefisso = match nome {
        "net.tumas.Tumasd1.Error.NonAutorizzato" => {
            testo_statico!("Autorizzazione negata", "Authorization denied")
        }
        "net.tumas.Tumasd1.Error.OperazioneInCorso" => {
            testo_statico!("Operazione già in corso", "Operation already in progress")
        }
        "net.tumas.Tumasd1.Error.ArgomentiNonValidi" => {
            testo_statico!("Argomenti non validi", "Invalid arguments")
        }
        "org.freedesktop.DBus.Error.ServiceUnknown"
        | "org.freedesktop.DBus.Error.NameHasNoOwner"
        | "org.freedesktop.DBus.Error.NoServer"
        | "org.freedesktop.DBus.Error.Disconnected" => return anyhow!(non_raggiungibile()),
        "org.freedesktop.DBus.Error.NoReply"
        | "org.freedesktop.DBus.Error.Timeout"
        | "org.freedesktop.DBus.Error.TimedOut" => return anyhow!(tempo_scaduto()),
        _ => testo_statico!("Errore di tumasd", "tumasd error"),
    };
    anyhow!("{prefisso}: {}", messaggio.unwrap_or(nome))
}

#[cfg(test)]
#[path = "prove_tumasd.rs"]
mod prove;
