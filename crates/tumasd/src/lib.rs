mod operazioni;

use std::future::Future;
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
}

pub trait Scrittore: Send + Sync {
    fn scrivi(&self, percorso: &str, contenuto: &str, modo: u32) -> anyhow::Result<()>;
}

pub trait Notificatore: Send + Sync {
    fn operazione_finita(&self, operazione: &str, riuscita: bool, messaggio: &str);
}

pub struct Servizio<A> {
    autorizzatore: A,
    esecutore: Arc<dyn Esecutore>,
    scrittore: Arc<dyn Scrittore>,
    notificatore: Arc<dyn Notificatore>,
    stato: Arc<Mutex<Option<&'static str>>>,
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
        }
    }

    pub fn operazione_in_corso(&self) -> &'static str {
        self.stato.lock().unwrap().unwrap_or_default()
    }

    pub async fn aggiorna(&self, chiamante: &str) -> Result<(), Errore> {
        self.avvia(Operazione::Aggiorna, chiamante).await
    }

    pub async fn torna_indietro(&self, chiamante: &str) -> Result<(), Errore> {
        self.avvia(Operazione::TornaIndietro, chiamante).await
    }

    pub async fn imposta_tema_avvio(
        &self,
        chiamante: &str,
        palette: &str,
        variante: &str,
    ) -> Result<(), Errore> {
        let tema = Tema::valida(palette, variante)?;
        self.avvia(Operazione::ImpostaTemaAvvio(tema), chiamante)
            .await
    }

    async fn avvia(&self, operazione: Operazione, chiamante: &str) -> Result<(), Errore> {
        let (nome, azione) = operazione.identita();
        let prenotazione = Prenotazione::prendi(&self.stato, nome)?;
        match self.autorizzatore.autorizza(chiamante, azione).await {
            Ok(true) => {}
            Ok(false) => return Err(Errore::NonAutorizzato("Autorizzazione negata.".into())),
            Err(errore) => {
                eprintln!("Errore durante la verifica dell'autorizzazione: {errore:#}");
                let messaggio = "Non è stato possibile verificare l'autorizzazione.";
                return Err(Errore::NonAutorizzato(messaggio.into()));
            }
        }

        let esecutore = Arc::clone(&self.esecutore);
        let scrittore = Arc::clone(&self.scrittore);
        let notificatore = Arc::clone(&self.notificatore);
        thread::Builder::new()
            .spawn(move || {
                let risultato = operazione.esegui(esecutore.as_ref(), scrittore.as_ref());
                let (riuscita, messaggio) = match risultato {
                    Ok(()) => (true, "La modifica sarà attiva dal prossimo riavvio.".into()),
                    Err(errore) => (false, format!("{errore:#}")),
                };
                drop(prenotazione);
                notificatore.operazione_finita(nome, riuscita, &messaggio);
            })
            .map_err(|errore| {
                Errore::OperazioneFallita(format!(
                    "Impossibile avviare il thread dell'operazione: {errore}."
                ))
            })?;
        Ok(())
    }
}

struct Prenotazione(Arc<Mutex<Option<&'static str>>>);

impl Prenotazione {
    fn prendi(
        stato: &Arc<Mutex<Option<&'static str>>>,
        nome: &'static str,
    ) -> Result<Self, Errore> {
        let mut corrente = stato.lock().unwrap();
        if let Some(in_corso) = *corrente {
            let messaggio = format!("Operazione già in corso: {in_corso}.");
            return Err(Errore::OperazioneInCorso(messaggio));
        }
        *corrente = Some(nome);
        Ok(Self(Arc::clone(stato)))
    }
}

impl Drop for Prenotazione {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = None;
    }
}
