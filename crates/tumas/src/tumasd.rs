use std::{io::ErrorKind, sync::mpsc, thread, time::Duration};

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use zbus::{
    DBusError, Error, Message,
    blocking::{Proxy, connection::Builder, proxy::SignalIterator},
    zvariant::DynamicType,
};

const NOME: &str = "net.tumas.Tumasd1";
const OGGETTO: &str = "/net/tumas/Tumasd1";
const TEMPO_MASSIMO: Duration = Duration::from_secs(600);
const TEMPO_ATTESA_SEGNALE: Duration = Duration::from_secs(45 * 60);
const TEMPO_SCADUTO: &str = "Tempo scaduto in attesa di tumasd. Riprova.";
const NON_RAGGIUNGIBILE: &str =
    "Impossibile contattare tumasd. Verifica che il servizio sia installato e attivo.";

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
    fn attendi_operazione_finita(&mut self, id: u64, operazione: &str) -> Result<EsitoOperazione>;
}

pub(crate) fn esegui_aggiorna(client: &mut impl ClientTumasd) -> Result<&'static str> {
    esegui_operazione(
        client,
        "aggiornamento",
        ClientTumasd::aggiorna,
        "Aggiornamento preparato. Sarà attivo dal prossimo riavvio.",
    )
}

pub(crate) fn esegui_torna_indietro(client: &mut impl ClientTumasd) -> Result<&'static str> {
    esegui_operazione(
        client,
        "ritorno alla versione precedente",
        ClientTumasd::torna_indietro,
        "Ritorno alla versione precedente preparato. Sarà attivo dal prossimo riavvio.",
    )
}

pub(crate) fn esegui_operazione<C: ClientTumasd>(
    client: &mut C,
    operazione: &str,
    chiama: impl FnOnce(&mut C) -> Result<u64>,
    successo: &'static str,
) -> Result<&'static str> {
    client.iscrivi_operazione_finita()?;
    let id = chiama(client)?;
    let esito = client.attendi_operazione_finita(id, operazione)?;
    if !esito.riuscita {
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
        let (proxy, _) = self
            .iscrizione
            .as_ref()
            .context("Errore di tumasd: iscrizione al segnale mancante")?;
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

    fn attendi_operazione_finita(&mut self, id: u64, _operazione: &str) -> Result<EsitoOperazione> {
        let (proxy, segnali) = self
            .iscrizione
            .take()
            .context("Errore di tumasd: iscrizione al segnale mancante")?;
        let (invia, ricevi) = mpsc::channel();
        thread::Builder::new()
            .spawn(move || {
                let eventi = segnali.map(EsitoOperazione::da_segnale);
                let esito =
                    scegli_esito(eventi, id).unwrap_or_else(|| Err(anyhow!(NON_RAGGIUNGIBILE)));
                let _ = invia.send(esito);
            })
            .context("Errore di tumasd: impossibile avviare l'ascolto del segnale")?;

        match ricevi.recv_timeout(TEMPO_ATTESA_SEGNALE) {
            Ok(esito) => esito,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // La chiusura sblocca il thread se è ancora in attesa di un segnale.
                let _ = proxy.connection().clone().close();
                bail!(TEMPO_SCADUTO);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => bail!(NON_RAGGIUNGIBILE),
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
            anyhow!(TEMPO_SCADUTO)
        }
        Error::Address(_) | Error::Connection(..) | Error::Handshake(_) | Error::InputOutput(_) => {
            anyhow!(NON_RAGGIUNGIBILE)
        }
        altro => anyhow!("Errore di tumasd: {altro}"),
    }
}

fn traduci_risposta(nome: &str, messaggio: Option<&str>) -> anyhow::Error {
    let prefisso = match nome {
        "net.tumas.Tumasd1.Error.NonAutorizzato" => "Autorizzazione negata",
        "net.tumas.Tumasd1.Error.OperazioneInCorso" => "Operazione già in corso",
        "net.tumas.Tumasd1.Error.ArgomentiNonValidi" => "Argomenti non validi",
        "org.freedesktop.DBus.Error.ServiceUnknown"
        | "org.freedesktop.DBus.Error.NameHasNoOwner"
        | "org.freedesktop.DBus.Error.NoServer"
        | "org.freedesktop.DBus.Error.Disconnected" => return anyhow!(NON_RAGGIUNGIBILE),
        "org.freedesktop.DBus.Error.NoReply"
        | "org.freedesktop.DBus.Error.Timeout"
        | "org.freedesktop.DBus.Error.TimedOut" => return anyhow!(TEMPO_SCADUTO),
        _ => "Errore di tumasd",
    };
    anyhow!("{prefisso}: {}", messaggio.unwrap_or(nome))
}

#[cfg(test)]
#[path = "prove_tumasd.rs"]
mod prove;
