use std::{env, fs, path::PathBuf, process::ExitCode};

use anyhow::{Context, Result, bail};
use clap::{Arg, ArgAction, CommandFactory, Parser, Subcommand, error::ErrorKind};

mod app;
mod compat;
mod hardware;
mod migra;
mod stato;
mod theme;
mod tumasd;

const MODELLO_AIUTO: &str = "{about}\n\nUso: {usage}\n\n{all-args}";

#[derive(Parser)]
#[command(
    about = "Strumenti per Tumas OS",
    version,
    disable_version_flag = true,
    disable_help_flag = true,
    disable_help_subcommand = true,
    help_template = MODELLO_AIUTO,
    override_usage = "tumas [COMANDO]",
    subcommand_help_heading = "Comandi",
    arg(Arg::new("aiuto").short('h').long("help").global(true)
        .action(ArgAction::Help).help_heading("Opzioni").help("Mostra questo aiuto")),
    arg(Arg::new("versione").short('V').long("version")
        .action(ArgAction::Version).help_heading("Opzioni").help("Mostra la versione di tumas"))
)]
struct Cli {
    #[command(subcommand)]
    comando: Option<Comando>,
}

#[derive(Subcommand)]
enum Comando {
    #[command(disable_help_flag = true, help_template = MODELLO_AIUTO)]
    /// Mostra il nome e la versione del sistema
    Versione,
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas stato [--json]"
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
        override_usage = "tumas theme <COMANDO>",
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
        override_usage = "tumas install ID [--si]"
    )]
    /// Installa un'applicazione da Flathub
    Install {
        #[arg(hide = true, allow_hyphen_values = true)]
        id: Option<String>,
        /// Non chiede conferma a flatpak
        #[arg(long, help_heading = "Opzioni")]
        si: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas remove ID [--si]"
    )]
    /// Rimuove un'applicazione installata
    Remove {
        #[arg(hide = true, allow_hyphen_values = true)]
        id: Option<String>,
        /// Non chiede conferma a flatpak
        #[arg(long, help_heading = "Opzioni")]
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
        override_usage = "tumas search TESTO"
    )]
    /// Cerca applicazioni su Flathub
    Search {
        #[arg(hide = true, allow_hyphen_values = true)]
        testo: Option<String>,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat <COMANDO>",
        subcommand_help_heading = "Comandi"
    )]
    /// Esegue programmi Windows e mostra il supporto disponibile
    Compat {
        #[command(subcommand)]
        comando: compat::Comando,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas migra <COMANDO>",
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
    match Cli::try_parse_from(compat::argomenti_cli()).map(|cli| cli.comando) {
        Ok(Some(Comando::Versione)) => mostra_versione(),
        Ok(Some(Comando::Stato { json })) => stato::mostra(json),
        Ok(Some(Comando::Update)) => {
            stampa_esito(tumasd::esegui_aggiorna(&mut tumasd::ClientDbus::default()))
        }
        Ok(Some(Comando::Rollback)) => stampa_esito(tumasd::esegui_torna_indietro(
            &mut tumasd::ClientDbus::default(),
        )),
        Ok(Some(Comando::Theme { comando })) => comando.esegui(),
        Ok(Some(Comando::Install { id, si })) => {
            return app::installa(&id.context("Uso: tumas install ID [--si]")?, si);
        }
        Ok(Some(Comando::Remove { id, si })) => {
            return app::rimuovi(&id.context("Uso: tumas remove ID [--si]")?, si);
        }
        Ok(Some(Comando::List)) => return app::elenca(),
        Ok(Some(Comando::Search { testo })) => {
            return app::cerca(&testo.context("Uso: tumas search TESTO")?);
        }
        Ok(Some(Comando::Compat { comando })) => return comando.esegui(),
        Ok(Some(Comando::Migra { comando })) => return comando.esegui(),
        Ok(Some(Comando::Hardware { json })) => return hardware::mostra(json),
        Ok(None) => Cli::command()
            .print_help()
            .context("Impossibile mostrare l’aiuto"),
        Err(errore) if errore.kind() == ErrorKind::DisplayHelp => {
            errore.print().context("Impossibile mostrare l’aiuto")
        }
        Err(errore) if errore.kind() == ErrorKind::DisplayVersion => {
            errore.print().context("Impossibile mostrare la versione")
        }
        Err(_) => bail!("Argomenti non validi. Usa «tumas --help» per vedere l’aiuto."),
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
    let contenuto = fs::read_to_string(&percorso)
        .with_context(|| format!("Impossibile leggere il file «{}»", percorso.display()))?;
    let (mut nome, mut image_version, mut version_id) = (None, None, None);
    for (chiave, valore) in contenuto.lines().filter_map(|riga| riga.split_once('=')) {
        match chiave.trim() {
            "PRETTY_NAME" => nome = Some(togli_virgolette(valore.trim())),
            "IMAGE_VERSION" => image_version = Some(togli_virgolette(valore.trim())),
            "VERSION_ID" => version_id = Some(togli_virgolette(valore.trim())),
            _ => {}
        }
    }
    let nome = nome.context("Chiave PRETTY_NAME mancante nel file del sistema")?;
    let versione = image_version
        .or(version_id)
        .context("Chiave IMAGE_VERSION o VERSION_ID mancante nel file del sistema")?;
    println!("Nome: {nome}\nVersione: {versione}");
    Ok(())
}

pub(crate) fn togli_virgolette(valore: &str) -> &str {
    match valore.as_bytes() {
        [b'"', .., b'"'] | [b'\'', .., b'\''] => &valore[1..valore.len() - 1],
        _ => valore,
    }
}
