use std::{env, io, process::Command};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::lingua::{testo, testo_statico};

#[derive(Deserialize)]
pub(crate) struct StatoRpmOstree {
    deployments: Vec<Deployment>,
}

impl StatoRpmOstree {
    pub(crate) fn avviata(&self) -> Result<&Deployment> {
        self.deployments
            .iter()
            .find(|deployment| deployment.booted)
            .context(testo_statico!(
                "rpm-ostree non riporta l'immagine avviata.",
                "rpm-ostree does not report the booted image."
            ))
    }

    pub(crate) fn prossima(&self) -> Option<&Deployment> {
        self.deployments.first()
    }

    pub(crate) fn prossima_in_uso(&self) -> bool {
        self.prossima().is_some_and(|deployment| deployment.booted)
    }

    pub(crate) fn checksum_in_attesa(&self) -> Option<&str> {
        self.deployments
            .iter()
            .find(|deployment| deployment.staged)
            .map(|deployment| deployment.checksum.as_str())
    }
}

#[derive(Deserialize)]
pub(crate) struct Deployment {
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
    #[serde(rename = "requested-packages", default)]
    richiesti: Option<Vec<String>>,
}

impl Deployment {
    pub(crate) fn richiesti(&self) -> &[String] {
        self.richiesti.as_deref().unwrap_or_default()
    }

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

pub(crate) fn leggi() -> Result<StatoRpmOstree> {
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

    serde_json::from_slice(&output.stdout).map_err(|errore| {
        anyhow::anyhow!(testo!(
            "output di rpm-ostree non valido: {errore}",
            "invalid rpm-ostree output: {errore}",
            errore = errore
        ))
    })
}

pub(super) fn mostra(json: bool) -> Result<()> {
    let stato = leggi()?;
    let avviata = stato.avviata()?;
    let aggiornamento = stato
        .prossima()
        .into_iter()
        .chain(stato.deployments.iter().skip(1))
        .find(|deployment| deployment.staged);
    let riepilogo = Riepilogo {
        avviata: ImmagineAvviata {
            immagine: avviata.immagine.as_deref().unwrap_or(&avviata.osname),
            versione: avviata.version.as_deref().unwrap_or("sconosciuta"),
            digest: avviata.digest_breve(),
        },
        aggiornamento: aggiornamento.map(|deployment| Aggiornamento {
            versione: deployment.version.as_deref().unwrap_or("sconosciuta"),
            digest: deployment.digest_breve(),
        }),
        rollback: stato
            .deployments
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

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn legge_il_checksum_della_prima_versione_in_attesa() {
        for (deployments, atteso) in [
            (
                r#"[
                    {"booted":true,"checksum":"avviata","osname":"tumas"},
                    {"booted":false,"staged":true,"checksum":"prima","osname":"tumas"},
                    {"booted":false,"staged":true,"checksum":"seconda","osname":"tumas"}
                ]"#,
                Some("prima"),
            ),
            (
                r#"[{"booted":false,"staged":false,"checksum":"precedente","osname":"tumas"}]"#,
                None,
            ),
            (
                r#"[{"booted":false,"checksum":"precedente","osname":"tumas"}]"#,
                None,
            ),
        ] {
            let stato: StatoRpmOstree =
                serde_json::from_str(&format!(r#"{{"deployments":{deployments}}}"#)).unwrap();
            assert_eq!(stato.checksum_in_attesa(), atteso);
        }
    }

    #[test]
    fn riconosce_se_la_prossima_versione_e_in_uso() {
        for (deployments, atteso) in [
            (
                r#"[
                    {"booted":true,"checksum":"avviata","osname":"tumas"},
                    {"booted":false,"checksum":"precedente","osname":"tumas"}
                ]"#,
                true,
            ),
            (
                r#"[
                    {"booted":false,"checksum":"precedente","osname":"tumas"},
                    {"booted":true,"checksum":"avviata","osname":"tumas"}
                ]"#,
                false,
            ),
            (
                r#"[
                    {"booted":false,"staged":true,"checksum":"in-attesa","osname":"tumas"},
                    {"booted":true,"checksum":"avviata","osname":"tumas"}
                ]"#,
                false,
            ),
            ("[]", false),
        ] {
            let stato: StatoRpmOstree =
                serde_json::from_str(&format!(r#"{{"deployments":{deployments}}}"#)).unwrap();
            assert_eq!(stato.prossima_in_uso(), atteso, "{deployments}");
        }
    }
}
