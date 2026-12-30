use std::{
    fmt::Display,
    fs,
    io::{self, Write},
    path::Path,
    process::{Command, ExitCode, Output, Stdio},
};

use anyhow::{Result, anyhow, bail};
use clap::Subcommand;
use serde::Serialize;

use crate::{
    MODELLO_AIUTO, compat,
    lingua::{testo, testo_statico},
};

const PERCORSO_SCRIPT: &str = "/usr/libexec/tumas-openh264";
const RIGA_CISCO: &str = "OpenH264 Video Codec provided by Cisco Systems, Inc.";

#[derive(Subcommand)]
pub(crate) enum Comando {
    #[command(
        name = "status",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas codec status [--json]"
    )]
    /// Mostra lo stato del codec H.264
    Stato {
        /// Stampa il riepilogo in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        name = "enable",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas codec enable"
    )]
    /// Attiva il codec H.264
    Attiva,
    #[command(
        name = "disable",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas codec disable"
    )]
    /// Disattiva il codec H.264
    Disattiva,
    #[command(
        name = "license",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas codec license"
    )]
    /// Mostra la licenza del codec H.264
    Licenza,
}

pub(crate) fn esegui(comando: Option<Comando>) -> Result<ExitCode> {
    let script = script();
    if !Path::new(script.get_program()).is_file() {
        return Err(componente_mancante());
    }

    match comando.unwrap_or(Comando::Stato { json: false }) {
        Comando::Stato { json } => mostra_stato(script, json),
        Comando::Attiva => cambia_stato(script, Azione::Attiva),
        Comando::Disattiva => cambia_stato(script, Azione::Disattiva),
        Comando::Licenza => mostra_licenza(script),
    }
}

fn script() -> Command {
    compat::comando_sostituibile("TUMAS_OPENH264", PERCORSO_SCRIPT)
}

fn pkexec() -> Command {
    compat::comando_sostituibile("TUMAS_PKEXEC", "pkexec")
}

fn utente_effettivo() -> Option<u32> {
    let stato = fs::read_to_string("/proc/self/status").ok()?;
    let riga = stato.lines().find(|riga| riga.starts_with("Uid:"))?;
    riga.split_whitespace().nth(2)?.parse().ok()
}

#[derive(Serialize)]
struct StatoCodec<'a> {
    stato: &'a str,
    versione: Option<&'a str>,
    attribuzione: &'static str,
}

fn mostra_stato(mut script: Command, json: bool) -> Result<ExitCode> {
    let output = script
        .arg("status")
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| {
            if errore.kind() == io::ErrorKind::NotFound {
                componente_mancante()
            } else {
                errore_avvio_script(errore)
            }
        })?;
    if !output.status.success() {
        bail!(testo!(
            "Impossibile leggere lo stato del codec H.264: {motivo}",
            "Cannot read the H.264 codec status: {motivo}",
            motivo = motivo_uscita(&output)
        ));
    }

    let risposta = String::from_utf8_lossy(&output.stdout);
    let (mut stato, mut versione) = ("", "");
    for (chiave, valore) in risposta.lines().filter_map(|riga| riga.split_once('=')) {
        match chiave.trim() {
            "stato" => stato = valore.trim(),
            "versione" => versione = valore.trim(),
            _ => {}
        }
    }

    let (etichetta, suggerimento) = match stato {
        "attivo" => (
            testo_statico!("attivo", "enabled"),
            testo_statico!(
                "Per disattivarlo: tumas codec disable",
                "To disable it: tumas codec disable"
            ),
        ),
        "disattivato" => (
            testo_statico!("disattivato", "disabled"),
            testo_statico!(
                "Per attivarlo: tumas codec enable",
                "To enable it: tumas codec enable"
            ),
        ),
        "da-scaricare" => (
            testo_statico!("da scaricare", "to download"),
            testo_statico!(
                "Si scarica da solo appena c'è la rete, oppure subito con tumas codec enable.",
                "It downloads automatically as soon as the network is available, or right away with tumas codec enable."
            ),
        ),
        _ => bail!(testo!(
            "Risposta di tumas-openh264 non riconosciuta: «{testo}».",
            r#"Unrecognized response from tumas-openh264: "{testo}"."#,
            testo = risposta.trim()
        )),
    };

    let versione = (!versione.is_empty()).then_some(versione);
    if json {
        let riepilogo = StatoCodec {
            stato,
            versione,
            attribuzione: RIGA_CISCO,
        };
        println!("{}", serde_json::to_string_pretty(&riepilogo)?);
        return Ok(ExitCode::SUCCESS);
    }

    println!("H.264 (OpenH264): {etichetta}");
    if let Some(versione) = versione {
        println!(
            "{}",
            testo!(
                "Versione: {versione}",
                "Version: {versione}",
                versione = versione
            )
        );
    }
    println!("{RIGA_CISCO}");
    println!("{suggerimento}");
    Ok(ExitCode::SUCCESS)
}

enum Azione {
    Attiva,
    Disattiva,
}

impl Azione {
    fn errore(&self, motivo: impl Display) -> String {
        match self {
            Self::Attiva => testo!(
                "Impossibile attivare il codec H.264: {motivo}",
                "Cannot enable the H.264 codec: {motivo}",
                motivo = motivo
            ),
            Self::Disattiva => testo!(
                "Impossibile disattivare il codec H.264: {motivo}",
                "Cannot disable the H.264 codec: {motivo}",
                motivo = motivo
            ),
        }
    }
}

fn cambia_stato(script: Command, azione: Azione) -> Result<ExitCode> {
    let (sottocomando, conferma) = match azione {
        Azione::Attiva => {
            println!("{RIGA_CISCO}");
            io::stdout().flush()?;
            (
                "enable",
                testo_statico!(
                    "Codec H.264 attivato. Riavvia il browser e i programmi video aperti.",
                    "H.264 codec enabled. Restart the browser and the open video programs."
                ),
            )
        }
        Azione::Disattiva => (
            "disable",
            testo_statico!("Codec H.264 disattivato.", "H.264 codec disabled."),
        ),
    };

    // Se /proc non permette di leggere l'UID effettivo, usiamo pkexec, che
    // funziona anche quando viene invocato da root.
    let tramite_pkexec = utente_effettivo() != Some(0);
    let mut comando = if tramite_pkexec {
        // Il valore selezionato da comando_sostituibile resta il percorso
        // assoluto di sistema in produzione e indica lo script finto nei test.
        let mut comando = pkexec();
        comando.arg(script.get_program());
        comando
    } else {
        script
    };

    let output = comando
        .arg(sottocomando)
        .stdin(Stdio::inherit())
        .output()
        .map_err(|errore| anyhow!(azione.errore(errore)))?;
    if tramite_pkexec && matches!(output.status.code(), Some(126 | 127)) {
        bail!(testo_statico!(
            "Autorizzazione non concessa.",
            "Authorization not granted."
        ));
    }
    if !output.status.success() {
        bail!(azione.errore(motivo_uscita(&output)));
    }

    println!("{conferma}");
    Ok(ExitCode::SUCCESS)
}

fn mostra_licenza(mut script: Command) -> Result<ExitCode> {
    let output = script
        .arg("license")
        .output()
        .map_err(errore_avvio_script)?;
    let stdout = io::stdout().write_all(&output.stdout);
    io::stderr().write_all(&output.stderr)?;
    stdout?;
    Ok(if output.status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn componente_mancante() -> anyhow::Error {
    anyhow!(testo_statico!(
        "Questa versione di Tumas OS non ha ancora il componente del codec H.264. Aggiorna il sistema con «tumas update».",
        r#"This version of Tumas OS does not have the H.264 codec component yet. Update the system with "tumas update"."#
    ))
}

fn errore_avvio_script(errore: io::Error) -> anyhow::Error {
    anyhow!(testo!(
        "Impossibile eseguire tumas-openh264: {errore}",
        "Cannot run tumas-openh264: {errore}",
        errore = errore
    ))
}

fn motivo_uscita(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let motivo = stderr.trim();
    if motivo.is_empty() {
        compat::descrivi_uscita(output.status, "tumas-openh264")
    } else {
        motivo.to_owned()
    }
}
