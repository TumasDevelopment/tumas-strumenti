use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus, Stdio},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use clap::Subcommand;
use serde::{Deserialize, Serialize};

use crate::{MODELLO_AIUTO, app::flatpak};

const BOTTLES: &str = "com.usebottles.bottles";
const STEAM: &str = "com.valvesoftware.Steam";
const HEROIC: &str = "com.heroicgameslauncher.hgl";
const NTSYNC: &str = "/dev/ntsync";
const DXVK: &str = "/usr/lib64/wine-wow64/wine/x86_64-windows/dxvk-d3d11.dll";
const GAMEMODE: &str = "/usr/bin/gamemoded";
const USO_RUN: &str = "tumas compat run FILE [ARGOMENTI...]";
const ERRORE_ARGOMENTI: &str =
    "Gli argomenti aggiuntivi sono ammessi solo per i file .exe eseguiti con Wine.";

pub(crate) fn argomenti_cli() -> Vec<OsString> {
    let mut argomenti: Vec<_> = env::args_os().collect();
    if let [_, compat, run, file, _, ..] = argomenti.as_slice()
        && compat == "compat"
        && run == "run"
        && file != "--"
    {
        // Clap riconosce le opzioni prima di acquisire il primo valore di argomenti.
        argomenti.insert(4, "--".into());
    }
    argomenti
}

#[derive(Subcommand)]
pub(crate) enum Comando {
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = USO_RUN,
        trailing_var_arg = true
    )]
    /// Esegue un programma Windows con Bottles o Wine
    Run {
        #[arg(hide = true, allow_hyphen_values = true)]
        file: Option<String>,
        #[arg(hide = true)]
        argomenti: Vec<String>,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat stato [--json]"
    )]
    /// Mostra lo stato del supporto per i programmi Windows
    Stato {
        /// Stampa lo stato in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat lista [TESTO] [--json]"
    )]
    /// Elenca i programmi Windows e il loro supporto
    Lista {
        #[arg(hide = true, allow_hyphen_values = true)]
        testo: Option<String>,
        /// Stampa l'elenco in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
}

impl Comando {
    pub(crate) fn esegui(self) -> Result<ExitCode> {
        match self {
            Self::Run { file, argomenti } => avvia(
                &file.with_context(|| format!("Uso: {USO_RUN}"))?,
                &argomenti,
            ),
            Self::Stato { json } => {
                mostra_stato(json)?;
                Ok(ExitCode::SUCCESS)
            }
            Self::Lista { testo, json } => {
                mostra_lista(testo.as_deref(), json)?;
                Ok(ExitCode::SUCCESS)
            }
        }
    }
}

fn wine() -> Command {
    if cfg!(debug_assertions) {
        Command::new(env::var_os("TUMAS_WINE").unwrap_or_else(|| "wine".into()))
    } else {
        Command::new("wine")
    }
}

fn installato(id: &str) -> bool {
    ["--user", "--system"].into_iter().any(|ambito| {
        flatpak()
            .args(["info", ambito, id])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|stato| stato.success())
    })
}

fn avvia(file: &str, argomenti: &[String]) -> Result<ExitCode> {
    let msi = match Path::new(file).extension() {
        Some(estensione) if estensione.eq_ignore_ascii_case("exe") => false,
        Some(estensione) if estensione.eq_ignore_ascii_case("msi") => true,
        _ => bail!("Estensione non valida: {file}. Sono ammessi solo i file .exe e .msi."),
    };
    let metadati = fs::metadata(file).map_err(|errore| {
        if errore.kind() == io::ErrorKind::NotFound {
            anyhow!("File non trovato: {file}.")
        } else {
            anyhow!("Impossibile leggere il file «{file}»: {errore}")
        }
    })?;
    ensure!(metadati.is_file(), "Non è un file: {file}.");
    ensure!(!msi || argomenti.is_empty(), "{ERRORE_ARGOMENTI}");

    if installato(BOTTLES) {
        ensure!(argomenti.is_empty(), "{ERRORE_ARGOMENTI}");
        let stato = flatpak()
            .args(["run", BOTTLES, file])
            .status()
            .map_err(|errore| anyhow!("Impossibile eseguire flatpak: {errore}"))?;
        return Ok(esito_esecuzione(stato, "flatpak"));
    }

    println!(
        "Suggerimento: per gestire i programmi Windows si può installare Bottles con «tumas install {BOTTLES}»."
    );
    let mut comando = wine();
    if msi {
        comando.args(["msiexec", "/i", file]);
    } else {
        comando.arg(file).args(argomenti);
    }
    let stato = comando.status().map_err(|errore| {
        if errore.kind() == io::ErrorKind::NotFound {
            anyhow!("Bottles non è installato e Wine non è disponibile.")
        } else {
            anyhow!("Impossibile eseguire Wine: {errore}")
        }
    })?;
    Ok(esito_esecuzione(stato, "wine"))
}

fn descrivi_uscita(stato: ExitStatus, programma: &str) -> String {
    match stato.code() {
        Some(codice) => format!("{programma} è uscito con codice {codice}."),
        None => format!("{programma} è stato interrotto."),
    }
}

fn esito_esecuzione(stato: ExitStatus, programma: &str) -> ExitCode {
    if !stato.success() {
        eprintln!(
            "Esecuzione non riuscita: {}",
            descrivi_uscita(stato, programma)
        );
    }
    ExitCode::from(u8::try_from(stato.code().unwrap_or(1)).unwrap_or(1))
}

fn versione_wine() -> Result<Option<String>> {
    let output = match wine().arg("--version").output() {
        Ok(output) => output,
        Err(errore) if errore.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(errore) => bail!("Impossibile eseguire Wine: {errore}"),
    };
    ensure!(
        output.status.success(),
        "Impossibile leggere la versione di Wine: {}",
        descrivi_uscita(output.status, "wine")
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let versione = stdout.trim_end();
    Ok(Some(if versione.is_empty() {
        "sconosciuta".into()
    } else {
        versione.into()
    }))
}

fn radice() -> PathBuf {
    if cfg!(debug_assertions)
        && let Some(radice) = env::var_os("TUMAS_RADICE").filter(|valore| !valore.is_empty())
    {
        return PathBuf::from(radice);
    }
    PathBuf::from("/")
}

fn percorso(assoluto: &str) -> PathBuf {
    if cfg!(debug_assertions) {
        radice().join(assoluto.trim_start_matches('/'))
    } else {
        PathBuf::from(assoluto)
    }
}

#[derive(Serialize)]
struct Riepilogo {
    wine: Option<String>,
    bottles: bool,
    steam: bool,
    heroic: bool,
    ntsync: bool,
    dxvk: bool,
    gamemode: bool,
}

fn mostra_stato(json: bool) -> Result<()> {
    let riepilogo = Riepilogo {
        wine: versione_wine()?,
        bottles: installato(BOTTLES),
        steam: installato(STEAM),
        heroic: installato(HEROIC),
        ntsync: percorso(NTSYNC).exists(),
        dxvk: percorso(DXVK).exists(),
        gamemode: percorso(GAMEMODE).exists(),
    };
    if json {
        let output = serde_json::to_string_pretty(&riepilogo)
            .context("Impossibile generare il riepilogo JSON")?;
        println!("{output}");
    } else {
        println!(
            "Wine di sistema: {}",
            riepilogo.wine.as_deref().unwrap_or("non installato")
        );
        for (nome, presente, stato) in [
            ("Bottles", riepilogo.bottles, "installato"),
            ("Steam", riepilogo.steam, "installato"),
            ("Heroic", riepilogo.heroic, "installato"),
            ("NTSYNC", riepilogo.ntsync, "attivo"),
            ("DXVK", riepilogo.dxvk, "installato"),
            ("GameMode", riepilogo.gamemode, "attivo"),
        ] {
            let negazione = if presente { "" } else { "non " };
            println!("{nome}: {negazione}{stato}");
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct Elenco {
    #[serde(default)]
    programmi: Vec<Programma>,
}

#[derive(Deserialize, Serialize)]
struct Programma {
    nome: String,
    stato: String,
    via: String,
    #[serde(default)]
    nota: Option<String>,
}

impl Programma {
    fn valida(&self) -> Result<()> {
        ensure!(!self.nome.trim().is_empty(), "nome vuoto.");
        ensure!(
            matches!(
                self.stato.as_str(),
                "funziona" | "parziale" | "non funziona"
            ),
            "stato sconosciuto «{}» per «{}».",
            self.stato,
            self.nome
        );
        ensure!(
            matches!(
                self.via.as_str(),
                "bottles" | "steam" | "heroic" | "wine" | "nessuna"
            ),
            "via sconosciuta «{}» per «{}».",
            self.via,
            self.nome
        );
        Ok(())
    }
}

#[derive(Serialize)]
struct VoceElenco {
    #[serde(flatten)]
    programma: Programma,
    protondb: String,
}

fn mostra_lista(testo: Option<&str>, json: bool) -> Result<()> {
    let file = percorso("/usr/share/tumas/compat/programmi.toml");
    let percorso_file = file.display();
    let contenuto = fs::read_to_string(&file).map_err(|errore| {
        if errore.kind() == io::ErrorKind::NotFound {
            anyhow!("File dei programmi non trovato: {percorso_file}.")
        } else {
            anyhow!("Impossibile leggere il file dei programmi «{percorso_file}»: {errore}")
        }
    })?;
    let elenco: Elenco = toml::from_str(&contenuto)
        .map_err(|errore| anyhow!("File dei programmi non valido: {percorso_file}: {errore}"))?;
    for programma in &elenco.programmi {
        programma.valida().map_err(|errore| {
            anyhow!("File dei programmi non valido: {percorso_file}: {errore}")
        })?;
    }

    let filtro = testo.unwrap_or_default().to_lowercase();
    let voci: Vec<_> = elenco
        .programmi
        .into_iter()
        .filter(|programma| filtro.is_empty() || programma.nome.to_lowercase().contains(&filtro))
        .map(|mut programma| {
            programma.nota = programma.nota.filter(|nota| !nota.trim().is_empty());
            let protondb = format!(
                "https://www.protondb.com/search?q={}",
                codifica_url(&programma.nome)
            );
            VoceElenco {
                programma,
                protondb,
            }
        })
        .collect();

    if json {
        let output =
            serde_json::to_string_pretty(&voci).context("Impossibile generare l'elenco JSON")?;
        println!("{output}");
    } else {
        for (indice, voce) in voci.into_iter().enumerate() {
            if indice > 0 {
                println!();
            }
            let Programma {
                nome,
                stato,
                via,
                nota,
            } = voce.programma;
            println!("{nome}\n  Stato: {stato}\n  Via: {via}");
            if let Some(nota) = nota {
                println!("  Nota: {nota}");
            }
            println!("  ProtonDB: {}", voce.protondb);
        }
    }
    Ok(())
}

fn codifica_url(testo: &str) -> String {
    const ESADECIMALI: &[u8; 16] = b"0123456789ABCDEF";
    let mut codificato = String::with_capacity(testo.len());
    for byte in testo.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            codificato.push(char::from(byte));
        } else {
            codificato.push('%');
            codificato.push(char::from(ESADECIMALI[usize::from(byte >> 4)]));
            codificato.push(char::from(ESADECIMALI[usize::from(byte & 0x0F)]));
        }
    }
    codificato
}
