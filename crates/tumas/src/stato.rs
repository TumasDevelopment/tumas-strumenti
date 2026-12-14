use std::{env, io, process::Command};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::lingua::{testo, testo_statico};

#[derive(Deserialize)]
struct StatoRpmOstree {
    deployments: Vec<Deployment>,
}

#[derive(Deserialize)]
struct Deployment {
    booted: bool,
    #[serde(default)]
    staged: bool,
    #[serde(default)]
    version: Option<String>,
    checksum: String,
    #[serde(rename = "container-image-reference-digest", default)]
    digest_immagine: Option<String>,
    #[serde(rename = "container-image-reference")]
    immagine: Option<String>,
    osname: String,
}

impl Deployment {
    fn digest_breve(&self) -> String {
        let digest = self
            .digest_immagine
            .as_deref()
            .map(|digest| digest.strip_prefix("sha256:").unwrap_or(digest))
            .filter(|digest| !digest.is_empty())
            .unwrap_or(&self.checksum);
        digest.chars().take(12).collect()
    }
}

#[derive(Serialize)]
struct Riepilogo<'a> {
    avviata: ImmagineAvviata<'a>,
    aggiornamento: Option<Aggiornamento<'a>>,
    rollback: bool,
}

#[derive(Serialize)]
struct ImmagineAvviata<'a> {
    immagine: &'a str,
    versione: &'a str,
    digest: String,
}

#[derive(Serialize)]
struct Aggiornamento<'a> {
    versione: &'a str,
    digest: String,
}

pub(super) fn mostra(json: bool) -> Result<()> {
    let comando = env::var_os("TUMAS_RPM_OSTREE").unwrap_or_else(|| "rpm-ostree".into());
    let output = Command::new(comando)
        .args(["status", "--json"])
        .output()
        .map_err(|errore| {
            let messaggio = if errore.kind() == io::ErrorKind::NotFound {
                testo_statico!("rpm-ostree non trovato", "rpm-ostree not found")
            } else {
                testo_statico!("impossibile eseguire rpm-ostree", "cannot run rpm-ostree")
            };
            anyhow::anyhow!("{messaggio}: {errore}")
        })?;
    if !output.status.success() {
        bail!(testo!(
            "rpm-ostree status è fallito: {}",
            "rpm-ostree status failed: {}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        ));
    }

    let StatoRpmOstree { deployments } =
        serde_json::from_slice(&output.stdout).map_err(|errore| {
            anyhow::anyhow!(testo!(
                "output di rpm-ostree non valido: {errore}",
                "invalid rpm-ostree output: {errore}",
                errore = errore
            ))
        })?;
    let avviata = deployments
        .iter()
        .find(|deployment| deployment.booted)
        .context(testo_statico!(
            "rpm-ostree non riporta l'immagine avviata.",
            "rpm-ostree does not report the booted image."
        ))?;
    let riepilogo = Riepilogo {
        avviata: ImmagineAvviata {
            immagine: avviata.immagine.as_deref().unwrap_or(&avviata.osname),
            versione: avviata.version.as_deref().unwrap_or("sconosciuta"),
            digest: avviata.digest_breve(),
        },
        aggiornamento: deployments
            .iter()
            .find(|deployment| deployment.staged)
            .map(|deployment| Aggiornamento {
                versione: deployment.version.as_deref().unwrap_or("sconosciuta"),
                digest: deployment.digest_breve(),
            }),
        rollback: deployments
            .iter()
            .any(|deployment| !deployment.booted && !deployment.staged),
    };

    if json {
        let output = serde_json::to_string_pretty(&riepilogo).context(testo_statico!(
            "impossibile generare il riepilogo JSON",
            "cannot generate the JSON summary"
        ))?;
        println!("{output}");
    } else {
        let ImmagineAvviata {
            immagine,
            versione,
            digest,
        } = riepilogo.avviata;
        let etichetta = testo_statico!("Immagine avviata", "Booted image");
        println!("{etichetta}: {immagine}");
        let etichetta = testo_statico!("Versione", "Version");
        println!("{etichetta}: {}", versione_testo(versione));
        println!("Digest: {digest}");
        let aggiornamento = riepilogo
            .aggiornamento
            .map(|dati| format!("{} ({})", versione_testo(dati.versione), dati.digest))
            .unwrap_or_else(|| testo!("nessuno", "none"));
        let etichetta = testo_statico!(
            "Aggiornamento pronto per il prossimo avvio",
            "Update ready for the next boot"
        );
        println!("{etichetta}: {aggiornamento}");
        let rollback = if riepilogo.rollback {
            testo_statico!("disponibile", "available")
        } else {
            testo_statico!("non disponibile", "not available")
        };
        let etichetta = testo_statico!(
            "Ritorno alla versione precedente",
            "Rollback to the previous version"
        );
        println!("{etichetta}: {rollback}");
    }
    Ok(())
}

fn versione_testo(versione: &str) -> &str {
    if versione == "sconosciuta" {
        testo_statico!("sconosciuta", "unknown")
    } else {
        versione
    }
}
