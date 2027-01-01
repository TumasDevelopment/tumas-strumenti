use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, ensure};
use serde_json::Value;

use crate::{Errore, Esecutore, Scrittore};

pub const PERCORSO_TEMA: &str = "/etc/plasmalogin.conf.d/50-tumas-palette.conf";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Programma {
    Bootc,
    RpmOstree,
}

impl Programma {
    pub fn percorso(self) -> &'static str {
        match self {
            Self::Bootc => "/usr/bin/bootc",
            Self::RpmOstree => "/usr/bin/rpm-ostree",
        }
    }

    pub fn tempo_massimo(self, argomenti: &[&str]) -> Duration {
        match (self, argomenti.first().copied()) {
            (Self::Bootc, Some("upgrade"))
            | (Self::RpmOstree, Some("upgrade" | "install" | "uninstall")) => {
                Duration::from_secs(45 * 60)
            }
            (Self::Bootc, Some("status")) => Duration::from_secs(60),
            _ => Duration::from_secs(10 * 60),
        }
    }
}

pub(crate) enum Operazione {
    Aggiorna,
    TornaIndietro,
    ImpostaTemaAvvio(Tema),
    InstallaLibrerie(Vec<&'static str>),
    RimuoviLibrerie(Vec<&'static str>),
}

impl Operazione {
    pub(crate) fn identita(&self) -> (&'static str, &'static str) {
        match self {
            Self::Aggiorna => ("aggiornamento", "net.tumas.tumasd.aggiorna"),
            Self::TornaIndietro => (
                "ritorno alla versione precedente",
                "net.tumas.tumasd.torna-indietro",
            ),
            Self::ImpostaTemaAvvio(_) => ("tema di avvio", "net.tumas.tumasd.tema-avvio"),
            Self::InstallaLibrerie(_) => {
                ("installazione delle librerie", "net.tumas.tumasd.librerie")
            }
            Self::RimuoviLibrerie(_) => ("rimozione delle librerie", "net.tumas.tumasd.librerie"),
        }
    }

    pub(crate) fn esegui(
        self,
        esecutore: &dyn Esecutore,
        scrittore: &dyn Scrittore,
    ) -> anyhow::Result<()> {
        match self {
            Self::Aggiorna => esecutore
                .esegui(scegli_aggiornamento(esecutore), &["upgrade"])
                .context("Aggiornamento fallito"),
            Self::TornaIndietro => {
                torna_indietro(esecutore).context("Ritorno alla versione precedente fallito")
            }
            Self::ImpostaTemaAvvio(tema) => tema.applica(esecutore, scrittore),
            Self::InstallaLibrerie(pacchetti) => {
                let mut argomenti = vec!["install", "--idempotent", "--allow-inactive", "-y"];
                argomenti.extend(pacchetti);
                esecutore
                    .esegui(Programma::RpmOstree, &argomenti)
                    .context("Installazione delle librerie fallita")
            }
            Self::RimuoviLibrerie(pacchetti) => {
                let mut argomenti = vec!["uninstall", "--idempotent", "-y"];
                argomenti.extend(pacchetti);
                esecutore
                    .esegui(Programma::RpmOstree, &argomenti)
                    .context("Rimozione delle librerie fallita")
            }
        }
    }
}

fn leggi_stato(esecutore: &dyn Esecutore) -> anyhow::Result<Value> {
    let uscita = esecutore.leggi(Programma::Bootc, &["status", "--json"])?;
    let stato: Value = serde_json::from_str(&uscita).context("JSON non valido")?;
    ensure!(stato.is_object(), "JSON non previsto");
    Ok(stato)
}

fn scegli_aggiornamento(esecutore: &dyn Esecutore) -> Programma {
    match leggi_stato(esecutore) {
        Ok(stato)
            if ["staged", "booted"].into_iter().any(|versione| {
                stato["status"][versione]["incompatible"].as_bool() == Some(true)
            }) =>
        {
            eprintln!("Pacchetti aggiunti con rpm-ostree: uso rpm-ostree upgrade.");
            Programma::RpmOstree
        }
        Ok(stato) if stato["status"]["staged"].is_object() => {
            eprintln!("Modifiche in attesa del riavvio: uso rpm-ostree upgrade.");
            Programma::RpmOstree
        }
        Ok(_) => Programma::Bootc,
        Err(causa) => {
            eprintln!("Impossibile leggere lo stato di bootc, uso bootc upgrade: {causa:#}");
            Programma::Bootc
        }
    }
}

fn torna_indietro(esecutore: &dyn Esecutore) -> anyhow::Result<()> {
    let stato = match leggi_stato(esecutore) {
        Ok(stato) => stato,
        Err(causa) => {
            eprintln!("Impossibile leggere lo stato di bootc, uso bootc rollback: {causa:#}");
            return esecutore.esegui(Programma::Bootc, &["rollback"]);
        }
    };
    let stato = &stato["status"];
    if stato["rollback"]["incompatible"].as_bool() != Some(true) {
        // rollbackQueued è vero anche dopo la scelta dal menu di avvio,
        // dove bootc rollback non cambia l'ordine di avvio.
        if stato["rollback"].is_object()
            && stato["rollbackQueued"].as_bool() == Some(true)
            && !stato["staged"].is_object()
        {
            eprintln!("Ritorno già preparato o scelta dal menu di avvio: uso rpm-ostree rollback.");
            return esecutore.esegui(Programma::RpmOstree, &["rollback"]);
        }
        return esecutore.esegui(Programma::Bootc, &["rollback"]);
    }
    if stato["staged"].is_object() {
        // Con un ritorno già preparato, cleanup -p può eliminare la versione precedente.
        ensure!(
            stato["rollbackQueued"].as_bool() == Some(false),
            "Il ritorno risulta già preparato e ci sono altre modifiche in attesa. Riavviare prima di riprovare."
        );
        eprintln!(
            "Pacchetti aggiunti nella versione precedente: scarto le modifiche in attesa e uso rpm-ostree rollback."
        );
        esecutore
            .esegui(Programma::RpmOstree, &["cleanup", "-p"])
            .context("Impossibile scartare le modifiche in attesa")?;
    } else {
        eprintln!("Pacchetti aggiunti nella versione precedente: uso rpm-ostree rollback.");
    }
    esecutore.esegui(Programma::RpmOstree, &["rollback"])
}

pub(crate) struct Tema {
    cartella: &'static str,
    immagini: &'static str,
    plymouth: &'static str,
}

impl Tema {
    pub(crate) fn valida(palette: &str, variante: &str) -> Result<Self, Errore> {
        let (chiaro, scuro, cartella) = match palette {
            "tumas-it" => ("tumas-it-chiaro", "tumas-it", "TumasIT"),
            "solarized" => ("solarized-chiaro", "solarized", "Solarized"),
            "tumas-net" => ("tumas-net-chiaro", "tumas-net", "TumasDevelopment"),
            "tumas-org" => ("tumas-org", "tumas-org-scuro", "TumasFoundation"),
            _ => return Err(Errore::ArgomentiNonValidi("Palette non valida.".into())),
        };
        // Nella schermata di accesso, lo sfondo senza logo evita che il logo finisca dietro l'avatar.
        let (immagini, plymouth) = match variante {
            "chiaro" => ("accesso", chiaro),
            "scuro" => ("accesso_dark", scuro),
            _ => return Err(Errore::ArgomentiNonValidi("Variante non valida.".into())),
        };
        Ok(Self {
            cartella,
            immagini,
            plymouth,
        })
    }

    fn applica(self, esecutore: &dyn Esecutore, scrittore: &dyn Scrittore) -> anyhow::Result<()> {
        let uri = format!(
            "file:///usr/share/wallpapers/{}/contents/{}/3840x2160.png",
            self.cartella, self.immagini
        );
        let contenuto = format!(
            "[Greeter]\nWallpaperPlugin=org.kde.image\n\n[Greeter][Wallpaper][org.kde.image][General]\nImage={uri}\nPreviewImage={uri}\n"
        );
        scrittore
            .scrivi(PERCORSO_TEMA, &contenuto, 0o644)
            .context("Impossibile scrivere la configurazione della schermata di accesso")?;
        esecutore.esegui(Programma::RpmOstree, &[
            "kargs",
            "--delete-if-present=plymouth.splash=tumas-it",
            "--delete-if-present=plymouth.splash=tumas-it-chiaro",
            "--delete-if-present=plymouth.splash=solarized",
            "--delete-if-present=plymouth.splash=solarized-chiaro",
            "--delete-if-present=plymouth.splash=tumas-net",
            "--delete-if-present=plymouth.splash=tumas-net-chiaro",
            "--delete-if-present=plymouth.splash=tumas-org",
            "--delete-if-present=plymouth.splash=tumas-org-scuro",
            &format!("--append=plymouth.splash={}", self.plymouth),
        ]).context("Impossibile aggiornare il tema Plymouth. Il file della schermata di accesso resta modificato")
    }
}

pub fn scrivi_atomicamente(destinazione: &Path, contenuto: &str, modo: u32) -> io::Result<()> {
    static CONTATORE: AtomicU64 = AtomicU64::new(0);
    let cartella = destinazione.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let cartella = if cartella.as_os_str().is_empty() {
        Path::new(".")
    } else {
        cartella
    };
    let (temporaneo, mut file) = loop {
        let numero = CONTATORE.fetch_add(1, Ordering::Relaxed);
        let percorso = cartella.join(format!(".tumasd.{}.{numero}", std::process::id()));
        let mut opzioni = OpenOptions::new();
        opzioni.create_new(true).write(true).mode(0o600);
        match opzioni.open(&percorso) {
            Ok(file) => break (percorso, file),
            Err(errore) if errore.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(errore) => return Err(errore),
        }
    };

    let risultato = (|| {
        file.write_all(contenuto.as_bytes())?;
        file.sync_all()?;
        file.set_permissions(Permissions::from_mode(modo))?;
        fs::rename(&temporaneo, destinazione)
    })();
    if risultato.is_err()
        && let Err(errore) = fs::remove_file(temporaneo)
    {
        eprintln!("Impossibile rimuovere il file temporaneo: {errore}");
    }
    risultato?;
    File::open(cartella)?.sync_all()
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn assegna_il_tempo_massimo_in_base_al_comando() {
        for (programma, argomenti, secondi) in [
            (Programma::Bootc, &["upgrade", "--quiet"][..], 2700),
            (Programma::Bootc, &["rollback"][..], 600),
            (Programma::RpmOstree, &["rollback"][..], 600),
            (Programma::RpmOstree, &["cleanup", "-p"][..], 600),
            (Programma::RpmOstree, &["kargs"][..], 600),
            (Programma::RpmOstree, &["upgrade"][..], 2700),
            (Programma::RpmOstree, &["install", "pacchetto"][..], 2700),
            (Programma::RpmOstree, &["uninstall", "pacchetto"][..], 2700),
            (Programma::Bootc, &["status"][..], 60),
            (Programma::Bootc, &["status", "--json"][..], 60),
            (Programma::RpmOstree, &["status"][..], 600),
            (Programma::Bootc, &["altro", "upgrade"][..], 600),
            (Programma::Bootc, &[][..], 600),
        ] {
            assert_eq!(
                programma.tempo_massimo(argomenti),
                Duration::from_secs(secondi)
            );
        }
    }
}
