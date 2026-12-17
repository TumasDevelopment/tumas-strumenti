pub mod librerie;
mod operazioni;

use std::collections::HashSet;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use operazioni::{Operazione, Tema};
pub use operazioni::{PERCORSO_TEMA, Programma, scrivi_atomicamente};

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "net.tumas.Tumasd1.Error")]
pub enum Errore {
    NonAutorizzato(String),
    OperazioneInCorso(String),
    ArgomentiNonValidi(String),
    OperazioneFallita(String),
}

pub trait Autorizzatore: Sync {
    fn autorizza(
        &self,
        nome: &str,
        azione: &str,
    ) -> impl Future<Output = anyhow::Result<bool>> + Send;
}

pub trait Esecutore: Send + Sync {
    fn esegui(&self, programma: Programma, argomenti: &[&str]) -> anyhow::Result<()>;
    fn leggi(&self, programma: Programma, argomenti: &[&str]) -> anyhow::Result<String>;
}

pub trait Scrittore: Send + Sync {
    fn scrivi(&self, percorso: &str, contenuto: &str, modo: u32) -> anyhow::Result<()>;
}

pub trait Notificatore: Send + Sync {
    fn operazione_finita(&self, id: u64, operazione: &str, riuscita: bool, messaggio: &str);
}

pub struct Servizio<A> {
    autorizzatore: A,
    esecutore: Arc<dyn Esecutore>,
    scrittore: Arc<dyn Scrittore>,
    notificatore: Arc<dyn Notificatore>,
    stato: Arc<Mutex<Option<&'static str>>>,
    verifiche_in_attesa: Mutex<HashSet<String>>,
    prossimo_id: AtomicU64,
}

impl<A: Autorizzatore> Servizio<A> {
    pub fn nuovo(
        autorizzatore: A,
        esecutore: impl Esecutore + 'static,
        scrittore: impl Scrittore + 'static,
        notificatore: impl Notificatore + 'static,
    ) -> Self {
        Self {
            autorizzatore,
            esecutore: Arc::new(esecutore),
            scrittore: Arc::new(scrittore),
            notificatore: Arc::new(notificatore),
            stato: Arc::default(),
            verifiche_in_attesa: Mutex::default(),
            prossimo_id: AtomicU64::new(1),
        }
    }

    pub fn operazione_in_corso(&self) -> &'static str {
        self.stato.lock().unwrap().unwrap_or_default()
    }

    pub async fn aggiorna(&self, chiamante: &str) -> Result<u64, Errore> {
        self.avvia(Operazione::Aggiorna, chiamante).await
    }

    pub async fn torna_indietro(&self, chiamante: &str) -> Result<u64, Errore> {
        self.avvia(Operazione::TornaIndietro, chiamante).await
    }

    pub async fn imposta_tema_avvio(
        &self,
        chiamante: &str,
        palette: &str,
        variante: &str,
    ) -> Result<u64, Errore> {
        let tema = Tema::valida(palette, variante)?;
        self.avvia(Operazione::ImpostaTemaAvvio(tema), chiamante)
            .await
    }

    pub async fn installa_librerie(
        &self,
        chiamante: &str,
        gruppi: &[String],
    ) -> Result<u64, Errore> {
        let pacchetti = librerie::pacchetti_validati(gruppi)?;
        self.avvia(Operazione::InstallaLibrerie(pacchetti), chiamante)
            .await
    }

    pub async fn rimuovi_librerie(
        &self,
        chiamante: &str,
        gruppi: &[String],
    ) -> Result<u64, Errore> {
        let pacchetti = librerie::pacchetti_validati(gruppi)?;
        self.avvia(Operazione::RimuoviLibrerie(pacchetti), chiamante)
            .await
    }

    async fn avvia(&self, operazione: Operazione, chiamante: &str) -> Result<u64, Errore> {
        let (nome, azione) = operazione.identita();
        let corrente = *self.stato.lock().unwrap();
        Prenotazione::verifica_libera(corrente)?;

        let verifica = VerificaInAttesa::prendi(&self.verifiche_in_attesa, chiamante)?;
        let esito = self.autorizzatore.autorizza(chiamante, azione).await;
        drop(verifica);
        match esito {
            Ok(true) => {}
            Ok(false) => return Err(Errore::NonAutorizzato("Autorizzazione negata.".into())),
            Err(errore) => {
                eprintln!("Errore durante la verifica dell'autorizzazione: {errore:#}");
                let messaggio = "Non è stato possibile verificare l'autorizzazione.";
                return Err(Errore::NonAutorizzato(messaggio.into()));
            }
        }

        let prenotazione = Prenotazione::prendi(&self.stato, nome)?;
        let id = self
            .prossimo_id
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| {
                Errore::OperazioneFallita("Identificativi delle operazioni esauriti.".into())
            })?;
        let esecutore = Arc::clone(&self.esecutore);
        let scrittore = Arc::clone(&self.scrittore);
        let notificatore = Arc::clone(&self.notificatore);
        thread::Builder::new()
            .spawn(move || {
                let messaggio_errore = match &operazione {
                    Operazione::Aggiorna => "Aggiornamento non riuscito.",
                    Operazione::TornaIndietro => "Ritorno alla versione precedente non riuscito.",
                    Operazione::ImpostaTemaAvvio(_) => "Impostazione del tema di avvio non riuscita.",
                    Operazione::InstallaLibrerie(_) => "Installazione delle librerie non riuscita.",
                    Operazione::RimuoviLibrerie(_) => "Rimozione delle librerie non riuscita.",
                };
                let risultato = operazione.esegui(esecutore.as_ref(), scrittore.as_ref());
                let (riuscita, messaggio) = match risultato {
                    Ok(()) => (true, "La modifica sarà attiva dal prossimo riavvio.".into()),
                    Err(errore) => {
                        eprintln!("Operazione {id} ({nome}) non riuscita: {errore:#}");
                        (
                            false,
                            format!("{messaggio_errore} Dettagli nel registro di sistema: journalctl -u tumasd."),
                        )
                    }
                };
                drop(prenotazione);
                notificatore.operazione_finita(id, nome, riuscita, &messaggio);
            })
            .map_err(|errore| {
                Errore::OperazioneFallita(format!(
                    "Impossibile avviare il thread dell'operazione: {errore}."
                ))
            })?;
        Ok(id)
    }
}

const LIMITE_VERIFICHE_IN_ATTESA: usize = 8;

struct VerificaInAttesa<'a> {
    verifiche: &'a Mutex<HashSet<String>>,
    chiamante: &'a str,
}

impl<'a> VerificaInAttesa<'a> {
    fn prendi(verifiche: &'a Mutex<HashSet<String>>, chiamante: &'a str) -> Result<Self, Errore> {
        let mut attesa = verifiche.lock().unwrap();
        if attesa.len() >= LIMITE_VERIFICHE_IN_ATTESA || attesa.contains(chiamante) {
            return Err(Errore::OperazioneInCorso(
                "Troppe richieste in attesa.".into(),
            ));
        }
        attesa.insert(chiamante.to_owned());
        Ok(Self {
            verifiche,
            chiamante,
        })
    }
}

impl Drop for VerificaInAttesa<'_> {
    fn drop(&mut self) {
        self.verifiche.lock().unwrap().remove(self.chiamante);
    }
}

struct Prenotazione(Arc<Mutex<Option<&'static str>>>);

impl Prenotazione {
    fn verifica_libera(corrente: Option<&str>) -> Result<(), Errore> {
        if let Some(in_corso) = corrente {
            let messaggio = format!("Operazione già in corso: {in_corso}.");
            return Err(Errore::OperazioneInCorso(messaggio));
        }
        Ok(())
    }

    fn prendi(
        stato: &Arc<Mutex<Option<&'static str>>>,
        nome: &'static str,
    ) -> Result<Self, Errore> {
        let mut corrente = stato.lock().unwrap();
        Self::verifica_libera(*corrente)?;
        *corrente = Some(nome);
        Ok(Self(Arc::clone(stato)))
    }
}

impl Drop for Prenotazione {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = None;
    }
}
