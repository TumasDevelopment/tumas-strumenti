use std::{env, io, process::Command};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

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
                "rpm-ostree non trovato"
            } else {
                "impossibile eseguire rpm-ostree"
            };
            anyhow::anyhow!("{messaggio}: {errore}")
        })?;
    if !output.status.success() {
        bail!(
            "rpm-ostree status è fallito: {}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        );
    }

    let StatoRpmOstree { deployments } = serde_json::from_slice(&output.stdout)
        .map_err(|errore| anyhow::anyhow!("output di rpm-ostree non valido: {errore}"))?;
    let avviata = deployments
        .iter()
        .find(|deployment| deployment.booted)
        .context("rpm-ostree non riporta l'immagine avviata.")?;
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
        let output = serde_json::to_string_pretty(&riepilogo)
            .context("impossibile generare il riepilogo JSON")?;
        println!("{output}");
    } else {
        let ImmagineAvviata {
            immagine,
            versione,
            digest,
        } = riepilogo.avviata;
        println!("Immagine avviata: {immagine}");
        println!("Versione: {versione}");
        println!("Digest: {digest}");
        let aggiornamento = riepilogo
            .aggiornamento
            .map(|dati| format!("{} ({})", dati.versione, dati.digest))
            .unwrap_or_else(|| "nessuno".to_owned());
        println!("Aggiornamento pronto per il prossimo avvio: {aggiornamento}");
        let rollback = if riepilogo.rollback {
            "disponibile"
        } else {
            "non disponibile"
        };
        println!("Ritorno alla versione precedente: {rollback}");
    }
    Ok(())
}
