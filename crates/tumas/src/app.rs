use std::{
    env,
    io::{self, Write},
    process::{Command, ExitCode, ExitStatus},
};

use anyhow::{Context, Result, anyhow, ensure};

use crate::lingua::{testo, testo_statico};

pub fn installa(id: &str, si: bool) -> Result<ExitCode> {
    valida_id(id)?;
    let stato = comando_di_sistema("install", si)
        .args(["flathub", "--", id])
        .status()
        .map_err(errore_avvio)?;
    Ok(codice_uscita(
        stato,
        testo_statico!("Installazione non riuscita", "Installation failed"),
        "",
    ))
}

pub fn rimuovi(id: &str, si: bool) -> Result<ExitCode> {
    valida_id(id)?;
    let stato = comando_di_sistema("uninstall", si)
        .args(["--", id])
        .status()
        .map_err(errore_avvio)?;
    Ok(codice_uscita(
        stato,
        testo_statico!("Rimozione non riuscita", "Removal failed"),
        "",
    ))
}

pub fn elenca() -> Result<ExitCode> {
    let output = flatpak()
        .args(["list", "--app", "--columns=application,name,version,origin"])
        .output()
        .map_err(errore_avvio)?;
    if output.status.success() {
        let testo = std::str::from_utf8(&output.stdout).with_context(|| {
            testo_statico!(
                "output di flatpak list non valido: testo non UTF-8",
                "invalid flatpak list output: text is not UTF-8"
            )
        })?;
        let elenco = formatta_elenco(testo)?;
        io::stdout().write_all(elenco.as_bytes()).with_context(|| {
            testo_statico!(
                "Impossibile stampare l’elenco delle applicazioni",
                "Cannot print the application list"
            )
        })?;
    }
    Ok(codice_uscita(
        output.status,
        testo_statico!(
            "Lettura delle applicazioni non riuscita",
            "Reading applications failed"
        ),
        &String::from_utf8_lossy(&output.stderr),
    ))
}

pub fn cerca(testo: &str) -> Result<ExitCode> {
    valida_testo(testo)?;
    let output = flatpak()
        .args(["search", "--", testo])
        .output()
        .map_err(errore_avvio)?;
    if output.status.success() {
        io::stdout().write_all(&output.stdout).with_context(|| {
            testo_statico!(
                "Impossibile stampare i risultati della ricerca",
                "Cannot print the search results"
            )
        })?;
    }
    Ok(codice_uscita(
        output.status,
        testo_statico!("Ricerca non riuscita", "Search failed"),
        &String::from_utf8_lossy(&output.stderr),
    ))
}

fn valida_id(id: &str) -> Result<()> {
    let mut parti = id.split('.');
    ensure!(
        id.len() <= 255
            && parti.clone().count() >= 3
            && parti.all(|parte| {
                matches!(
                    parte.as_bytes().first(),
                    Some(b'a'..=b'z' | b'A'..=b'Z' | b'_')
                ) && parte.bytes().all(|carattere| {
                    carattere.is_ascii_alphanumeric() || matches!(carattere, b'_' | b'-')
                })
            }),
        testo!(
            "Identificativo Flatpak non valido: {id}\n\
         Usa al massimo 255 byte e almeno tre parti separate da punti, con solo lettere ASCII, \
         cifre ASCII, trattino basso o trattino. Nessuna parte può cominciare con una cifra o un trattino.",
            "Invalid Flatpak ID: {id}\n\
         Use at most 255 bytes and at least three dot-separated parts, with only ASCII letters, \
         ASCII digits, underscore or hyphen. No part may start with a digit or hyphen.",
            id = id
        )
    );
    Ok(())
}

fn valida_testo(testo: &str) -> Result<()> {
    ensure!(
        !testo.is_empty(),
        testo_statico!(
            "Testo di ricerca non valido: non può essere vuoto.",
            "Invalid search text: it cannot be empty."
        )
    );
    ensure!(
        testo.chars().count() <= 100,
        testo_statico!(
            "Testo di ricerca non valido: supera i 100 caratteri.",
            "Invalid search text: it exceeds 100 characters."
        )
    );
    ensure!(
        !testo.starts_with('-'),
        testo_statico!(
            "Testo di ricerca non valido: non può cominciare con un trattino.",
            "Invalid search text: it cannot start with a hyphen."
        )
    );
    Ok(())
}

fn formatta_elenco(testo: &str) -> Result<String> {
    let mut elenco = String::from("ID\tNome\tVersione\tOrigine\n");
    for (indice, riga) in testo.lines().enumerate() {
        if riga.is_empty() {
            continue;
        }
        let campi: Vec<_> = riga.split('\t').collect();
        let [id, nome, versione, origine] = campi.as_slice() else {
            return Err(anyhow!(testo!(
                "output di flatpak list non valido alla riga {}: attesi 4 campi, trovati {}",
                "invalid flatpak list output at line {}: expected 4 fields, found {}",
                indice + 1,
                campi.len()
            )));
        };
        let versione = if versione.is_empty() {
            "sconosciuta"
        } else {
            versione
        };
        elenco.push_str(&format!("{id}\t{nome}\t{versione}\t{origine}\n"));
    }
    Ok(elenco)
}

pub(crate) fn flatpak() -> Command {
    if cfg!(debug_assertions) {
        Command::new(env::var_os("TUMAS_FLATPAK").unwrap_or_else(|| "flatpak".into()))
    } else {
        Command::new("flatpak")
    }
}

fn comando_di_sistema(azione: &str, si: bool) -> Command {
    let mut comando = flatpak();
    comando.args([azione, "--system"]);
    if si {
        comando.arg("--noninteractive");
    }
    comando
}

fn errore_avvio(errore: io::Error) -> anyhow::Error {
    let messaggio = if errore.kind() == io::ErrorKind::NotFound {
        testo_statico!("flatpak non trovato", "flatpak not found")
    } else {
        testo_statico!("Impossibile eseguire flatpak", "Cannot run flatpak")
    };
    anyhow!("{messaggio}: {errore}")
}

fn codice_uscita(stato: ExitStatus, messaggio: &str, dettaglio: &str) -> ExitCode {
    if stato.success() {
        return ExitCode::SUCCESS;
    }
    let codice = match stato.code() {
        Some(codice) => {
            let dettaglio = testo!(
                "flatpak è uscito con codice {}.",
                "flatpak exited with code {}.",
                codice
            );
            eprintln!("{messaggio}: {dettaglio}");
            ExitCode::from(u8::try_from(codice).unwrap_or(1))
        }
        None => {
            let dettaglio =
                testo_statico!("flatpak è stato interrotto.", "flatpak was interrupted.");
            eprintln!("{messaggio}: {dettaglio}");
            ExitCode::FAILURE
        }
    };
    let dettaglio = dettaglio.trim_end();
    if !dettaglio.is_empty() {
        eprintln!("{dettaglio}");
    }
    codice
}
