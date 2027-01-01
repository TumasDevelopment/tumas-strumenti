use std::{env, fs, path::PathBuf, process::ExitCode};

use anyhow::{Context, Result, bail};
use clap::{Arg, ArgAction, FromArgMatches, Parser, Subcommand, error::ErrorKind};

use crate::lingua::testo;

mod aiuto;
mod app;
mod codec;
mod compat;
mod componenti;
mod hardware;
mod librerie;
mod lingua;
mod migra;
mod oscura;
mod report;
mod stato;
mod theme;
mod tumasd;

const MODELLO_AIUTO: &str = "{about}\n\nUso: {usage}\n\n{all-args}";

#[derive(Parser)]
#[command(
    about = "Strumenti per Tumas OS",
    version,
    propagate_version = true,
    disable_version_flag = true,
    disable_help_flag = true,
    disable_help_subcommand = true,
    help_template = MODELLO_AIUTO,
    override_usage = "tumas [COMMAND]",
    subcommand_help_heading = "Comandi",
    arg(Arg::new("aiuto").short('h').long("help").global(true)
        .action(ArgAction::Help).help_heading("Opzioni").help("Mostra questo aiuto")),
    arg(Arg::new("versione").short('V').long("version").global(true)
        .action(ArgAction::Version).help_heading("Opzioni").help("Mostra la versione di tumas"))
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    comando: Option<Comando>,
}

#[derive(Subcommand)]
enum Comando {
    #[command(name = "version", disable_help_flag = true, help_template = MODELLO_AIUTO)]
    /// Mostra il nome e la versione del sistema
    Versione,
    #[command(
        name = "status",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas status [--json]"
    )]
    /// Mostra lo stato dell'immagine di sistema
    Stato {
        /// Stampa il riepilogo in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(disable_help_flag = true, help_template = MODELLO_AIUTO)]
    /// Prepara l'aggiornamento del sistema per il prossimo riavvio
    Update,
    #[command(disable_help_flag = true, help_template = MODELLO_AIUTO)]
    /// Prepara il ritorno alla versione precedente per il prossimo riavvio
    Rollback,
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas theme <COMMAND>",
        subcommand_help_heading = "Comandi"
    )]
    /// Gestisce il tema e lo sfondo del blocco schermo di Plasma
    Theme {
        #[command(subcommand)]
        comando: theme::Comando,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas install ID [--yes]"
    )]
    /// Installa un'applicazione da Flathub
    Install {
        #[arg(hide = true, allow_hyphen_values = true, value_parser = leggi_id)]
        id: Option<String>,
        /// Non chiede conferma a flatpak
        #[arg(long = "yes", help_heading = "Opzioni")]
        si: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas remove ID [--yes]"
    )]
    /// Rimuove un'applicazione installata
    Remove {
        #[arg(hide = true, allow_hyphen_values = true, value_parser = leggi_id)]
        id: Option<String>,
        /// Non chiede conferma a flatpak
        #[arg(long = "yes", help_heading = "Opzioni")]
        si: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas list"
    )]
    /// Elenca le applicazioni installate
    List,
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas search TEXT"
    )]
    /// Cerca applicazioni su Flathub
    Search {
        #[arg(hide = true, allow_hyphen_values = true)]
        testo: Option<String>,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat <COMMAND>",
        subcommand_help_heading = "Comandi"
    )]
    /// Esegue programmi Windows e mostra il supporto disponibile
    Compat {
        #[command(subcommand)]
        comando: compat::Comando,
    },
    #[command(
        name = "migrate",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas migrate <COMMAND>",
        subcommand_help_heading = "Comandi"
    )]
    /// Copia i file da Windows a Tumas OS
    Migra {
        #[command(subcommand)]
        comando: migra::Comando,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas hardware [--json]"
    )]
    /// Mostra un riepilogo del PC per la diagnosi
    Hardware {
        /// Stampa il riepilogo in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas codec [COMMAND]",
        subcommand_help_heading = "Comandi"
    )]
    /// Gestisce il codec H.264 (OpenH264) del sistema
    Codec {
        #[command(subcommand)]
        comando: Option<codec::Comando>,
    },
    #[command(
        name = "libs",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas libs [COMMAND]",
        subcommand_help_heading = "Comandi"
    )]
    /// Gestisce le librerie aggiuntive di Tumas OS
    Librerie {
        #[command(subcommand)]
        comando: Option<librerie::Comando>,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas report [--output FILE]"
    )]
    /// Crea un file di testo con i dati tecnici per l'assistenza
    Report {
        /// File in cui scrivere il report
        #[arg(long, value_name = "FILE", help_heading = "Opzioni")]
        output: Option<PathBuf>,
    },
}

fn leggi_id(id: &str) -> Result<String, &'static str> {
    // Conserva la validazione di app anche per gli ID che iniziano con un trattino.
    if id == "--si" || id.starts_with("--si=") {
        return Err("Opzione sconosciuta");
    }
    Ok(id.to_owned())
}

fn main() -> ExitCode {
    match esegui() {
        Ok(codice) => codice,
        Err(errore) => {
            eprintln!("{errore}");
            ExitCode::FAILURE
        }
    }
}

fn esegui() -> Result<ExitCode> {
    let mut comando = aiuto::comando_localizzato();
    let risultato = comando
        .clone()
        .try_get_matches_from(compat::argomenti_cli())
        .and_then(|matches| Cli::from_arg_matches(&matches));
    match risultato.map(|cli| cli.comando) {
        Ok(Some(Comando::Versione)) => mostra_versione(),
        Ok(Some(Comando::Stato { json })) => stato::mostra(json),
        Ok(Some(Comando::Update)) => stampa_esito(tumasd::esegui_aggiorna(
            &mut tumasd::ClientDbus::default(),
            || stato::leggi().map(|stato| stato.checksum_in_attesa().map(str::to_owned)),
        )),
        Ok(Some(Comando::Rollback)) => stampa_esito(tumasd::esegui_torna_indietro(
            &mut tumasd::ClientDbus::default(),
            || stato::leggi().map(|stato| stato.prossima_in_uso()),
        )),
        Ok(Some(Comando::Theme { comando })) => comando.esegui(),
        Ok(Some(Comando::Install { id, si })) => {
            return app::installa(
                &id.with_context(|| {
                    testo!(
                        "Uso: tumas install ID [--yes]",
                        "Usage: tumas install ID [--yes]"
                    )
                })?,
                si,
            );
        }
        Ok(Some(Comando::Remove { id, si })) => {
            return app::rimuovi(
                &id.with_context(|| {
                    testo!(
                        "Uso: tumas remove ID [--yes]",
                        "Usage: tumas remove ID [--yes]"
                    )
                })?,
                si,
            );
        }
        Ok(Some(Comando::List)) => return app::elenca(),
        Ok(Some(Comando::Search { testo })) => {
            return app::cerca(
                &testo.with_context(|| {
                    testo!("Uso: tumas search TEXT", "Usage: tumas search TEXT")
                })?,
            );
        }
        Ok(Some(Comando::Compat { comando })) => return comando.esegui(),
        Ok(Some(Comando::Migra { comando })) => return comando.esegui(),
        Ok(Some(Comando::Hardware { json })) => return hardware::mostra(json),
        Ok(Some(Comando::Codec { comando })) => return codec::esegui(comando),
        Ok(Some(Comando::Librerie { comando })) => return librerie::esegui(comando),
        Ok(Some(Comando::Report { output })) => return report::esegui(output.as_deref()),
        Ok(None) => comando
            .print_help()
            .with_context(|| testo!("Impossibile mostrare l'aiuto", "Cannot show the help")),
        Err(errore) if errore.kind() == ErrorKind::DisplayHelp => errore
            .print()
            .with_context(|| testo!("Impossibile mostrare l'aiuto", "Cannot show the help")),
        Err(errore) if errore.kind() == ErrorKind::DisplayVersion => {
            errore.print().with_context(|| {
                testo!(
                    "Impossibile mostrare la versione",
                    "Cannot show the version"
                )
            })
        }
        Err(_) => bail!(testo!(
            "Argomenti non validi. Usa «tumas --help» per vedere l'aiuto.",
            r#"Invalid arguments. Use "tumas --help" to see the help."#,
        )),
    }?;
    Ok(ExitCode::SUCCESS)
}

fn stampa_esito(esito: Result<&str>) -> Result<()> {
    println!("{}", esito?);
    Ok(())
}

fn mostra_versione() -> Result<()> {
    let percorso = env::var_os("TUMAS_OS_RELEASE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/etc/os-release"));
    let contenuto = fs::read_to_string(&percorso).with_context(|| {
        testo!(
            "Impossibile leggere il file «{file}»",
            r#"Cannot read the file "{file}""#,
            file = percorso.display()
        )
    })?;
    let (mut nome, mut image_version, mut version_id) = (None, None, None);
    for (chiave, valore) in contenuto.lines().filter_map(|riga| riga.split_once('=')) {
        match chiave.trim() {
            "PRETTY_NAME" => nome = Some(togli_virgolette(valore.trim())),
            "IMAGE_VERSION" => image_version = Some(togli_virgolette(valore.trim())),
            "VERSION_ID" => version_id = Some(togli_virgolette(valore.trim())),
            _ => {}
        }
    }
    let nome = nome.with_context(|| {
        testo!(
            "Chiave PRETTY_NAME mancante nel file del sistema",
            "Missing PRETTY_NAME key in the system file",
        )
    })?;
    let versione = image_version.or(version_id).with_context(|| {
        testo!(
            "Chiave IMAGE_VERSION o VERSION_ID mancante nel file del sistema",
            "Missing IMAGE_VERSION or VERSION_ID key in the system file",
        )
    })?;
    println!(
        "{}",
        testo!(
            "Nome: {nome}\nVersione: {versione}",
            "Name: {nome}\nVersion: {versione}",
            nome = nome,
            versione = versione,
        )
    );
    Ok(())
}

pub(crate) fn togli_virgolette(valore: &str) -> &str {
    match valore.as_bytes() {
        [b'"', .., b'"'] | [b'\'', .., b'\''] => &valore[1..valore.len() - 1],
        _ => valore,
    }
}
