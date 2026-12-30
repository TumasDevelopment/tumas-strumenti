use std::{
    env,
    ffi::OsString,
    fs::{self, OpenOptions},
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus, Stdio},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use clap::Subcommand;
use serde::{Deserialize, Serialize};

use crate::{
    MODELLO_AIUTO,
    app::flatpak,
    lingua::{Lingua, lingua, testo, testo_statico},
};

const BOTTLES: &str = "com.usebottles.bottles";
const STEAM: &str = "com.valvesoftware.Steam";
const HEROIC: &str = "com.heroicgameslauncher.hgl";
const NTSYNC: &str = "/dev/ntsync";
const DXVK: &str = "/etc/alternatives/wine-d3d11(x86-64)";
const DXVK_DLL: &str = "/usr/lib64/wine-wow64/wine/x86_64-windows/dxvk-d3d11.dll";
const VKD3D_PROTON: &str = "/etc/alternatives/wine-d3d12(x86-64)";
const VKD3D_PROTON_DLL: &str = "/usr/lib64/wine-wow64/wine/x86_64-windows/vkd3d-proton-d3d12.dll";
const GAMEMODE: &str = "/usr/bin/gamemoded";
const USO_RUN: &str = "tumas compat run FILE [ARGUMENTS...]";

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
        name = "status",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat status [--json]"
    )]
    /// Mostra lo stato del supporto per i programmi Windows
    Stato {
        /// Stampa lo stato in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        name = "list",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat list [TEXT] [--json]"
    )]
    /// Elenca i programmi Windows e il loro supporto
    Lista {
        #[arg(hide = true, allow_hyphen_values = true)]
        testo: Option<String>,
        /// Stampa l'elenco in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat dualboot [--json]"
    )]
    /// Mostra gli indizi del dual boot con Windows
    Dualboot {
        /// Stampa il riepilogo in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat vm [--json]"
    )]
    /// Mostra i controlli per Windows in macchina virtuale
    Vm {
        /// Stampa il riepilogo in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        name = "add",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas compat add [COMPONENT...] [--accept-license] [--json]"
    )]
    /// Installa i componenti di Microsoft per i programmi Windows
    Add {
        #[arg(hide = true, value_name = "COMPONENT")]
        componenti: Vec<String>,
        /// Accetta le licenze senza chiedere conferma
        #[arg(long = "accept-license", help_heading = "Opzioni")]
        accetta_licenza: bool,
        /// Stampa l'elenco in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
}

impl Comando {
    pub(crate) fn esegui(self) -> Result<ExitCode> {
        match self {
            Self::Run { file, argomenti } => avvia(
                &file.with_context(|| {
                    testo!("Uso: {USO_RUN}", "Usage: {USO_RUN}", USO_RUN = USO_RUN)
                })?,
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
            Self::Dualboot { json } => {
                mostra_dualboot(json)?;
                Ok(ExitCode::SUCCESS)
            }
            Self::Vm { json } => {
                mostra_vm(json)?;
                Ok(ExitCode::SUCCESS)
            }
            Self::Add {
                componenti,
                accetta_licenza,
                json,
            } => crate::componenti::esegui(&componenti, accetta_licenza, json),
        }
    }
}

pub(crate) fn comando_sostituibile(variabile: &str, nome: &str) -> Command {
    if cfg!(debug_assertions) {
        Command::new(env::var_os(variabile).unwrap_or_else(|| nome.into()))
    } else {
        Command::new(nome)
    }
}

pub(crate) fn wine() -> Command {
    comando_sostituibile("TUMAS_WINE", "wine")
}

fn lsblk() -> Command {
    comando_sostituibile("TUMAS_LSBLK", "lsblk")
}

fn timedatectl() -> Command {
    comando_sostituibile("TUMAS_TIMEDATECTL", "timedatectl")
}

fn df() -> Command {
    comando_sostituibile("TUMAS_DF", "df")
}

pub(crate) fn spazio_libero_in(destinazione: &Path, lingua: Lingua) -> Result<u128> {
    let percorso = destinazione.display();
    let errore_spazio = |errore: String| match lingua {
        Lingua::Italiano => {
            anyhow!("Impossibile controllare lo spazio libero in «{percorso}»: {errore}")
        }
        Lingua::Inglese => anyhow!("Cannot check free space in \"{percorso}\": {errore}"),
    };
    let output = df()
        .args(["--output=avail", "-B1"])
        .arg(destinazione)
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| {
            errore_spazio(match lingua {
                Lingua::Italiano => format!("df non è disponibile: {errore}"),
                Lingua::Inglese => format!("df is not available: {errore}"),
            })
        })?;
    if !output.status.success() {
        return Err(errore_spazio(descrivi_uscita_in(
            output.status,
            "df",
            lingua,
        )));
    }
    let testo = String::from_utf8_lossy(&output.stdout);
    let valore = testo
        .lines()
        .map(str::trim)
        .rfind(|riga| !riga.is_empty())
        .unwrap_or_default();
    valore.parse::<u64>().map(u128::from).map_err(|_| {
        errore_spazio(match lingua {
            Lingua::Italiano => format!("risposta di df non valida: «{valore}»."),
            Lingua::Inglese => format!("invalid df response: \"{valore}\"."),
        })
    })
}

pub(crate) fn installato(id: &str) -> bool {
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
        _ => bail!(testo!(
            "Estensione non valida: {file}. Sono ammessi solo i file .exe e .msi.",
            "Invalid extension: {file}. Only .exe and .msi files are allowed.",
            file = file
        )),
    };
    let metadati = fs::metadata(file).map_err(|errore| {
        if errore.kind() == io::ErrorKind::NotFound {
            anyhow!(testo!(
                "File non trovato: {file}.",
                "File not found: {file}.",
                file = file
            ))
        } else {
            anyhow!(testo!(
                "Impossibile leggere il file «{file}»: {errore}",
                r#"Cannot read the file "{file}": {errore}"#,
                file = file,
                errore = errore
            ))
        }
    })?;
    ensure!(
        metadati.is_file(),
        testo!("Non è un file: {file}.", "Not a file: {file}.", file = file)
    );
    let errore_argomenti = testo_statico!(
        "Gli argomenti aggiuntivi sono ammessi solo per i file .exe eseguiti con Wine.",
        "Additional arguments are only allowed for .exe files run with Wine."
    );
    ensure!(!msi || argomenti.is_empty(), errore_argomenti);

    if installato(BOTTLES) {
        ensure!(argomenti.is_empty(), errore_argomenti);
        let stato = flatpak()
            .args(["run", BOTTLES, file])
            .status()
            .map_err(|errore| {
                anyhow!(testo!(
                    "Impossibile eseguire flatpak: {errore}",
                    "Cannot run flatpak: {errore}",
                    errore = errore
                ))
            })?;
        return Ok(esito_esecuzione(stato, "flatpak"));
    }

    println!(
        "{}",
        testo!(
            "Suggerimento: per gestire i programmi Windows si può installare Bottles con «tumas install {BOTTLES}».",
            r#"Hint: to manage Windows programs you can install Bottles with "tumas install {BOTTLES}"."#,
            BOTTLES = BOTTLES
        )
    );
    let mut comando = wine();
    if msi {
        comando.args(["msiexec", "/i", file]);
    } else {
        comando.arg(file).args(argomenti);
    }
    let stato = comando.status().map_err(|errore| {
        if errore.kind() == io::ErrorKind::NotFound {
            anyhow!(testo_statico!(
                "Bottles non è installato e Wine non è disponibile.",
                "Bottles is not installed and Wine is not available."
            ))
        } else {
            anyhow!(errore_wine(errore))
        }
    })?;
    Ok(esito_esecuzione(stato, "wine"))
}

pub(crate) fn descrivi_uscita(stato: ExitStatus, programma: &str) -> String {
    descrivi_uscita_in(stato, programma, lingua())
}

fn descrivi_uscita_in(stato: ExitStatus, programma: &str, lingua: Lingua) -> String {
    match (lingua, stato.code()) {
        (Lingua::Italiano, Some(codice)) => format!("{programma} è uscito con codice {codice}."),
        (Lingua::Italiano, None) => format!("{programma} è stato interrotto."),
        (Lingua::Inglese, Some(codice)) => format!("{programma} exited with code {codice}."),
        (Lingua::Inglese, None) => format!("{programma} was interrupted."),
    }
}

fn esito_esecuzione(stato: ExitStatus, programma: &str) -> ExitCode {
    if !stato.success() {
        eprintln!(
            "{}",
            testo!(
                "Esecuzione non riuscita: {dettaglio}",
                "Execution failed: {dettaglio}",
                dettaglio = descrivi_uscita(stato, programma)
            )
        );
    }
    ExitCode::from(u8::try_from(stato.code().unwrap_or(1)).unwrap_or(1))
}

fn errore_wine(errore: io::Error) -> String {
    testo!(
        "Impossibile eseguire Wine: {errore}",
        "Cannot run Wine: {errore}",
        errore = errore
    )
}

fn versione_wine(versione_sconosciuta: &str) -> Result<Option<String>> {
    let output = match wine().arg("--version").output() {
        Ok(output) => output,
        Err(errore) if errore.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(errore) => bail!(errore_wine(errore)),
    };
    ensure!(
        output.status.success(),
        testo!(
            "Impossibile leggere la versione di Wine: {dettaglio}",
            "Cannot read the Wine version: {dettaglio}",
            dettaglio = descrivi_uscita(output.status, "wine")
        )
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let versione = stdout.trim_end();
    Ok(Some(if versione.is_empty() {
        versione_sconosciuta.into()
    } else {
        versione.into()
    }))
}

pub(crate) fn radice() -> PathBuf {
    if cfg!(debug_assertions)
        && let Some(radice) = env::var_os("TUMAS_RADICE").filter(|valore| !valore.is_empty())
    {
        return PathBuf::from(radice);
    }
    PathBuf::from("/")
}

pub(crate) fn percorso(assoluto: &str) -> PathBuf {
    if cfg!(debug_assertions) {
        radice().join(assoluto.trim_start_matches('/'))
    } else {
        PathBuf::from(assoluto)
    }
}

fn attivo(collegamento: &str, dll: &str) -> bool {
    fs::read_link(percorso(collegamento))
        .is_ok_and(|destinazione| destinazione == Path::new(dll) && percorso(dll).exists())
}

#[derive(Serialize)]
struct Riepilogo {
    wine: Option<String>,
    bottles: bool,
    steam: bool,
    heroic: bool,
    ntsync: bool,
    dxvk: bool,
    vkd3d_proton: bool,
    gamemode: bool,
}

fn mostra_stato(json: bool) -> Result<()> {
    let versione_sconosciuta = if json {
        "sconosciuta"
    } else {
        testo_statico!("sconosciuta", "unknown")
    };
    let riepilogo = Riepilogo {
        wine: versione_wine(versione_sconosciuta)?,
        bottles: installato(BOTTLES),
        steam: installato(STEAM),
        heroic: installato(HEROIC),
        ntsync: percorso(NTSYNC).exists(),
        dxvk: attivo(DXVK, DXVK_DLL),
        vkd3d_proton: attivo(VKD3D_PROTON, VKD3D_PROTON_DLL),
        gamemode: percorso(GAMEMODE).exists(),
    };
    if json {
        let output = serde_json::to_string_pretty(&riepilogo).with_context(|| {
            testo_statico!(
                "Impossibile generare il riepilogo JSON",
                "Cannot generate the JSON summary"
            )
        })?;
        println!("{output}");
    } else {
        let etichetta_wine = testo_statico!("Wine di sistema", "System Wine");
        let versione = riepilogo
            .wine
            .as_deref()
            .unwrap_or_else(|| testo_statico!("non installato", "not installed"));
        println!("{etichetta_wine}: {versione}");
        let installato = testo_statico!("installato", "installed");
        let attivo = testo_statico!("attivo", "active");
        for (nome, presente, stato) in [
            ("Bottles", riepilogo.bottles, installato),
            ("Steam", riepilogo.steam, installato),
            ("Heroic", riepilogo.heroic, installato),
            ("NTSYNC", riepilogo.ntsync, attivo),
            ("DXVK", riepilogo.dxvk, attivo),
            ("VKD3D-Proton", riepilogo.vkd3d_proton, attivo),
            ("GameMode", riepilogo.gamemode, attivo),
        ] {
            let negazione = if presente {
                ""
            } else {
                testo_statico!("non ", "not ")
            };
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
        ensure!(
            !self.nome.trim().is_empty(),
            testo_statico!("nome vuoto.", "empty name.")
        );
        ensure!(
            matches!(
                self.stato.as_str(),
                "funziona" | "parziale" | "non funziona"
            ),
            testo!(
                "stato sconosciuto «{stato}» per «{nome}».",
                r#"unknown status "{stato}" for "{nome}"."#,
                stato = self.stato,
                nome = self.nome
            )
        );
        ensure!(
            matches!(
                self.via.as_str(),
                "bottles" | "steam" | "heroic" | "wine" | "nessuna"
            ),
            testo!(
                "via sconosciuta «{via}» per «{nome}».",
                r#"unknown method "{via}" for "{nome}"."#,
                via = self.via,
                nome = self.nome
            )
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
            anyhow!(testo!(
                "File dei programmi non trovato: {percorso_file}.",
                "Programs file not found: {percorso_file}.",
                percorso_file = percorso_file
            ))
        } else {
            anyhow!(testo!(
                "Impossibile leggere il file dei programmi «{percorso_file}»: {errore}",
                r#"Cannot read the programs file "{percorso_file}": {errore}"#,
                percorso_file = percorso_file,
                errore = errore
            ))
        }
    })?;
    let errore_file = |errore: &dyn std::fmt::Display| {
        anyhow!(testo!(
            "File dei programmi non valido: {percorso_file}: {errore}",
            "Invalid programs file: {percorso_file}: {errore}",
            percorso_file = percorso_file,
            errore = errore
        ))
    };
    let elenco: Elenco = toml::from_str(&contenuto).map_err(|errore| errore_file(&errore))?;
    for programma in &elenco.programmi {
        programma.valida().map_err(|errore| errore_file(&errore))?;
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
        let output = serde_json::to_string_pretty(&voci).with_context(|| {
            testo_statico!(
                "Impossibile generare l'elenco JSON",
                "Cannot generate the JSON list"
            )
        })?;
        println!("{output}");
    } else {
        let etichetta_stato = testo_statico!("Stato", "Status");
        let etichetta_nota = testo_statico!("Nota", "Note");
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
            let (stato, via) = if lingua() == Lingua::Inglese {
                let stato = match stato.as_str() {
                    "funziona" => "works",
                    "parziale" => "partial",
                    "non funziona" => "does not work",
                    altro => altro,
                };
                let via = match via.as_str() {
                    "nessuna" => "none",
                    "bottles" => "Bottles",
                    "steam" => "Steam",
                    "heroic" => "Heroic",
                    "wine" => "Wine",
                    altro => altro,
                };
                (stato, via)
            } else {
                (stato.as_str(), via.as_str())
            };
            println!("{nome}\n  {etichetta_stato}: {stato}\n  Via: {via}");
            if let Some(nota) = nota {
                println!("  {etichetta_nota}: {nota}");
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

#[derive(Deserialize)]
struct Dischi {
    #[serde(default)]
    blockdevices: Vec<Blocco>,
}

#[derive(Deserialize)]
pub(crate) struct Blocco {
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) path: Option<String>,
    #[serde(default)]
    pub(crate) size: Option<u64>,
    #[serde(default)]
    pub(crate) fstype: Option<String>,
    #[serde(default)]
    pub(crate) parttype: Option<String>,
    #[serde(default)]
    pub(crate) label: Option<String>,
    #[serde(default)]
    pub(crate) mountpoints: Option<Vec<Option<String>>>,
    #[serde(default)]
    pub(crate) children: Option<Vec<Blocco>>,
}

const GUID_RIPRISTINO_WINDOWS: &str = "de94bba4-06d1-4d40-a16a-bfd50179d6ac";

impl Blocco {
    pub(crate) fn ripristino_windows(&self) -> bool {
        self.parttype
            .as_deref()
            .is_some_and(|tipo| tipo.eq_ignore_ascii_case(GUID_RIPRISTINO_WINDOWS))
    }
}

#[derive(Default, Serialize)]
struct RiepilogoDualboot {
    windows: Option<bool>,
    ntfs: Option<Vec<PartizioneNtfs>>,
    bitlocker: Option<Vec<PartizioneBitLocker>>,
    orologio_locale: Option<bool>,
}

#[derive(Serialize)]
struct PartizioneNtfs {
    percorso: String,
    etichetta: Option<String>,
    dimensione: String,
    montaggio: Option<String>,
}

#[derive(Serialize)]
struct PartizioneBitLocker {
    percorso: String,
    dimensione: String,
}

#[derive(Default)]
struct IndiziDischi {
    windows: bool,
    ntfs: Vec<PartizioneNtfs>,
    bitlocker: Vec<PartizioneBitLocker>,
}

impl IndiziDischi {
    fn visita(&mut self, blocco: Blocco, lingua_dati: Lingua) {
        const GUID_MSR: &str = "e3c9e316-0b5c-4db8-817d-f92df00215ae";
        let ripristino = blocco.ripristino_windows();
        self.windows |= ripristino
            || blocco
                .parttype
                .is_some_and(|tipo| tipo.eq_ignore_ascii_case(GUID_MSR));

        if !ripristino && let Some(tipo) = blocco.fstype {
            let ntfs = tipo.eq_ignore_ascii_case("ntfs");
            let bitlocker = tipo.eq_ignore_ascii_case("bitlocker");
            if ntfs || bitlocker {
                let percorso = blocco.path.or(blocco.name).unwrap_or_else(|| {
                    match lingua_dati {
                        Lingua::Italiano => "sconosciuto",
                        Lingua::Inglese => "unknown",
                    }
                    .into()
                });
                let dimensione = blocco.size.map_or_else(
                    || {
                        match lingua_dati {
                            Lingua::Italiano => "sconosciuta",
                            Lingua::Inglese => "unknown",
                        }
                        .into()
                    },
                    |byte| dimensione_leggibile(byte.into()),
                );
                if ntfs {
                    self.ntfs.push(PartizioneNtfs {
                        percorso,
                        etichetta: blocco
                            .label
                            .as_deref()
                            .map(str::trim)
                            .filter(|etichetta| !etichetta.is_empty())
                            .map(str::to_owned),
                        dimensione,
                        montaggio: blocco.mountpoints.and_then(|punti| {
                            punti.into_iter().flatten().find(|punto| !punto.is_empty())
                        }),
                    });
                } else {
                    self.windows = true;
                    self.bitlocker.push(PartizioneBitLocker {
                        percorso,
                        dimensione,
                    });
                }
            }
        }

        if let Some(figli) = blocco.children {
            for figlio in figli {
                self.visita(figlio, lingua_dati);
            }
        }
    }
}

pub(crate) fn leggi_dischi() -> Result<Vec<Blocco>, String> {
    leggi_dischi_in(Lingua::Italiano)
}

fn leggi_dischi_in(lingua: Lingua) -> Result<Vec<Blocco>, String> {
    let output = lsblk()
        .args([
            "-J",
            "-b",
            "-o",
            "NAME,PATH,SIZE,FSTYPE,PARTTYPE,LABEL,MOUNTPOINTS",
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| match lingua {
            Lingua::Italiano => format!("lsblk non è disponibile: {errore}"),
            Lingua::Inglese => format!("lsblk is not available: {errore}"),
        })?;
    if !output.status.success() {
        return Err(descrivi_uscita_in(output.status, "lsblk", lingua));
    }
    let dischi: Dischi = serde_json::from_slice(&output.stdout).map_err(|errore| match lingua {
        Lingua::Italiano => format!("Output di lsblk non valido: {errore}"),
        Lingua::Inglese => format!("Invalid lsblk output: {errore}"),
    })?;
    Ok(dischi.blockdevices)
}

fn rileva_dischi(lingua_dati: Lingua) -> Result<IndiziDischi, String> {
    let mut indizi = IndiziDischi::default();
    for blocco in leggi_dischi_in(lingua())? {
        indizi.visita(blocco, lingua_dati);
    }
    Ok(indizi)
}

fn rileva_orologio() -> Result<bool, String> {
    let output = timedatectl()
        .args(["show", "-p", "LocalRTC", "--value"])
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| {
            testo!(
                "timedatectl non è disponibile: {errore}",
                "timedatectl is not available: {errore}",
                errore = errore,
            )
        })?;
    if !output.status.success() {
        return Err(descrivi_uscita(output.status, "timedatectl"));
    }
    let valore = String::from_utf8_lossy(&output.stdout);
    let valore = valore.trim();
    if valore.eq_ignore_ascii_case("yes") {
        Ok(true)
    } else if valore.eq_ignore_ascii_case("no") {
        Ok(false)
    } else {
        Err(testo!(
            "Risposta di timedatectl non valida: «{valore}».",
            "Invalid timedatectl response: \"{valore}\".",
            valore = valore,
        ))
    }
}

pub(crate) fn dimensione_leggibile(byte: u128) -> String {
    if byte < 1024 {
        return format!("{byte} B");
    }
    let mut dimensione = byte as f64 / 1024.0;
    let mut unita = "KiB";
    for successiva in ["MiB", "GiB", "TiB"] {
        if dimensione < 1024.0 {
            break;
        }
        dimensione /= 1024.0;
        unita = successiva;
    }
    format!("{dimensione:.1} {unita}").replace('.', ",")
}

fn mostra_dualboot(json: bool) -> Result<()> {
    let lingua_dati = if json { Lingua::Italiano } else { lingua() };
    let dischi = rileva_dischi(lingua_dati);
    let orologio = rileva_orologio();
    let (mut riepilogo, errore_dischi) = match dischi {
        Ok(indizi) => (
            RiepilogoDualboot {
                windows: Some(indizi.windows),
                ntfs: Some(indizi.ntfs),
                bitlocker: Some(indizi.bitlocker),
                orologio_locale: None,
            },
            None,
        ),
        Err(errore) => (RiepilogoDualboot::default(), Some(errore)),
    };
    riepilogo.orologio_locale = orologio.as_ref().ok().copied();
    if json {
        let output = serde_json::to_string_pretty(&riepilogo).with_context(|| {
            testo_statico!(
                "Impossibile generare il riepilogo JSON",
                "Cannot generate the JSON summary",
            )
        })?;
        println!("{output}");
    } else {
        stampa_dualboot(&riepilogo);
    }
    if let Some(errore) = errore_dischi {
        eprintln!(
            "{}",
            testo!(
                "Avviso: impossibile leggere i dischi: {errore}",
                "Warning: cannot read the disks: {errore}",
                errore = errore,
            )
        );
    }
    if let Err(errore) = orologio {
        eprintln!(
            "{}",
            testo!(
                "Avviso: impossibile leggere l'orologio: {errore}",
                "Warning: cannot read the clock: {errore}",
                errore = errore,
            )
        );
    }
    Ok(())
}

fn stampa_dualboot(riepilogo: &RiepilogoDualboot) {
    let windows = match riepilogo.windows {
        Some(true) => testo_statico!("Windows: rilevato", "Windows: detected"),
        Some(false) => testo_statico!("Windows: non rilevato", "Windows: not detected"),
        None => testo_statico!("Windows: sconosciuto", "Windows: unknown"),
    };
    println!("{windows}");
    let ntfs = riepilogo.ntfs.as_deref();
    match ntfs {
        None => println!("{}", testo_statico!("NTFS: sconosciuto", "NTFS: unknown")),
        Some([]) => println!("{}", testo_statico!("NTFS: nessuna", "NTFS: none")),
        Some(partizioni) => {
            println!("NTFS:");
            for partizione in partizioni {
                let etichetta = partizione
                    .etichetta
                    .as_deref()
                    .unwrap_or(testo_statico!("senza etichetta", "no label"));
                let percorso = &partizione.percorso;
                let dimensione = &partizione.dimensione;
                let montaggio = match &partizione.montaggio {
                    Some(punto) => {
                        testo!("montata in {punto}", "mounted at {punto}", punto = punto)
                    }
                    None => testo!("non montata", "not mounted"),
                };
                println!("  {percorso}  «{etichetta}»  {dimensione}  {montaggio}");
            }
        }
    }
    let bitlocker = riepilogo.bitlocker.as_deref();
    match bitlocker {
        None => println!(
            "{}",
            testo_statico!("BitLocker: sconosciuto", "BitLocker: unknown")
        ),
        Some([]) => println!(
            "{}",
            testo_statico!("BitLocker: nessuna", "BitLocker: none")
        ),
        Some(partizioni) => {
            println!("BitLocker:");
            for partizione in partizioni {
                println!("  {}  {}", partizione.percorso, partizione.dimensione);
            }
        }
    }
    let orologio = match riepilogo.orologio_locale {
        Some(true) => testo_statico!("Orologio: ora locale", "Clock: local time"),
        Some(false) => testo_statico!("Orologio: UTC", "Clock: UTC"),
        None => testo_statico!("Orologio: sconosciuto", "Clock: unknown"),
    };
    println!("{orologio}");
    if bitlocker.is_some_and(|partizioni| !partizioni.is_empty()) {
        println!(
            "{}",
            testo_statico!(
                "Nota: le partizioni BitLocker si sbloccano in Dolphin con la password o la chiave di ripristino.",
                "Note: BitLocker partitions are unlocked in Dolphin with the password or recovery key.",
            )
        );
    }
    if riepilogo.windows == Some(true) && riepilogo.orologio_locale == Some(false) {
        println!(
            "{}",
            testo_statico!(
                "Suggerimento: Windows usa l'ora locale; Tumas OS può usare la stessa convenzione con «timedatectl set-local-rtc 1».",
                "Hint: Windows uses local time; Tumas OS can use the same convention with \"timedatectl set-local-rtc 1\".",
            )
        );
    }
    if ntfs.is_some_and(|partizioni| !partizioni.is_empty()) {
        println!(
            "{}",
            testo_statico!(
                "Suggerimento: disattiva l'Avvio rapido di Windows per usare le partizioni NTFS senza rischi.",
                "Hint: disable Windows Fast Startup to use NTFS partitions safely.",
            )
        );
    }
}

const RAM_MINIMA: u64 = 8_589_934_592;
const RAM_CONSIGLIATA: u64 = 17_179_869_184;
const SPAZIO_MINIMO: u128 = 34_359_738_368;

#[derive(Serialize)]
struct RiepilogoVm {
    virtualizzazione: Option<bool>,
    kvm: bool,
    ram_byte: Option<u64>,
    ram_livello: Option<&'static str>,
    spazio_libero_byte: Option<u128>,
    programmi: Programmi,
    pronto: bool,
    mancanti: Vec<&'static str>,
}

#[derive(Serialize)]
struct Programmi {
    winboat: bool,
    podman: bool,
    podman_compose: bool,
    freerdp: bool,
}

impl Programmi {
    fn controlli(&self) -> [(&'static str, &'static str, bool); 4] {
        [
            ("winboat", "WinBoat", self.winboat),
            ("podman", "Podman", self.podman),
            ("podman_compose", "podman-compose", self.podman_compose),
            ("freerdp", "FreeRDP", self.freerdp),
        ]
    }
}

fn leggi_virtualizzazione() -> Result<bool, String> {
    let cpuinfo = fs::read_to_string(percorso("/proc/cpuinfo")).map_err(|errore| {
        testo!(
            "impossibile leggere la virtualizzazione: {errore}",
            "cannot read virtualization: {errore}",
            errore = errore,
        )
    })?;
    Ok(cpuinfo
        .lines()
        .filter_map(|riga| riga.split_once(':'))
        .filter(|(chiave, _)| chiave.trim() == "flags")
        .any(|(_, valore)| {
            valore
                .split_whitespace()
                .any(|flag| matches!(flag, "vmx" | "svm"))
        }))
}

pub(crate) fn leggi_ram_in(lingua: Lingua) -> Result<u64, String> {
    let meminfo = fs::read_to_string(percorso("/proc/meminfo")).map_err(|errore| match lingua {
        Lingua::Italiano => format!("impossibile leggere la RAM: {errore}"),
        Lingua::Inglese => format!("cannot read RAM: {errore}"),
    })?;
    let valore = meminfo
        .lines()
        .find_map(|riga| riga.strip_prefix("MemTotal:"))
        .ok_or(match lingua {
            Lingua::Italiano => "impossibile leggere la RAM: voce MemTotal assente",
            Lingua::Inglese => "cannot read RAM: MemTotal entry is missing",
        })?
        .trim();
    let valore = valore.strip_suffix("kB").unwrap_or(valore).trim();
    valore
        .parse::<u64>()
        .ok()
        .and_then(|kilobyte| kilobyte.checked_mul(1024))
        .ok_or_else(|| match lingua {
            Lingua::Italiano => {
                format!("impossibile leggere la RAM: valore di MemTotal non valido: «{valore}».")
            }
            Lingua::Inglese => format!("cannot read RAM: invalid MemTotal value: \"{valore}\"."),
        })
}

fn rileva_programmi_vm() -> Programmi {
    let path = env::var_os("PATH");
    let presente = |nome: &str| {
        path.as_ref().is_some_and(|path| {
            env::split_paths(path).any(|cartella| {
                fs::metadata(cartella.join(nome)).is_ok_and(|metadati| {
                    metadati.is_file() && metadati.permissions().mode() & 0o111 != 0
                })
            })
        })
    };
    Programmi {
        winboat: presente("winboat"),
        podman: presente("podman"),
        podman_compose: presente("podman-compose"),
        freerdp: presente("xfreerdp") || presente("sdl-freerdp"),
    }
}

fn mostra_vm(json: bool) -> Result<()> {
    let virtualizzazione = leggi_virtualizzazione();
    let kvm = OpenOptions::new()
        .read(true)
        .write(true)
        .open(percorso("/dev/kvm"));
    let ram = leggi_ram_in(lingua());
    let spazio = env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .ok_or_else(|| anyhow!(testo_statico!("HOME non impostata", "HOME is not set")))
        .and_then(|home| spazio_libero_in(Path::new(&home), lingua()));

    let virtualizzazione_attiva = virtualizzazione.as_ref().ok().copied();
    let ram_byte = ram.as_ref().ok().copied();
    let ram_livello = ram_byte.map(|byte| match byte {
        RAM_CONSIGLIATA.. => "consigliata",
        RAM_MINIMA.. => "sufficiente",
        _ => "insufficiente",
    });
    let spazio_libero_byte = spazio.as_ref().ok().copied();
    let programmi = rileva_programmi_vm();
    let mancanti: Vec<_> = [
        ("virtualizzazione", virtualizzazione_attiva == Some(true)),
        ("kvm", kvm.is_ok()),
        ("ram", ram_byte.is_some_and(|byte| byte >= RAM_MINIMA)),
        (
            "spazio",
            spazio_libero_byte.is_some_and(|byte| byte >= SPAZIO_MINIMO),
        ),
    ]
    .into_iter()
    .chain(
        programmi
            .controlli()
            .map(|(id, _, presente)| (id, presente)),
    )
    .filter_map(|(id, soddisfatto)| (!soddisfatto).then_some(id))
    .collect();
    let riepilogo = RiepilogoVm {
        virtualizzazione: virtualizzazione_attiva,
        kvm: kvm.is_ok(),
        ram_byte,
        ram_livello,
        spazio_libero_byte,
        programmi,
        pronto: mancanti.is_empty(),
        mancanti,
    };
    if json {
        let output = serde_json::to_string_pretty(&riepilogo).with_context(|| {
            testo_statico!(
                "Impossibile generare il riepilogo JSON",
                "Cannot generate the JSON summary",
            )
        })?;
        println!("{output}");
    } else {
        stampa_vm(&riepilogo);
    }
    for errore in [
        virtualizzazione.err(),
        kvm.err()
            .filter(|errore| errore.kind() != io::ErrorKind::NotFound)
            .map(|errore| {
                testo!(
                    "impossibile aprire /dev/kvm: {errore}",
                    "cannot open /dev/kvm: {errore}",
                    errore = errore,
                )
            }),
        ram.err(),
        spazio.err().map(|errore| errore.to_string()),
    ]
    .into_iter()
    .flatten()
    {
        let prefisso = testo_statico!("Avviso", "Warning");
        eprintln!("{prefisso}: {errore}");
    }
    Ok(())
}

fn stampa_vm(riepilogo: &RiepilogoVm) {
    let virtualizzazione = match riepilogo.virtualizzazione {
        Some(true) => testo_statico!("Virtualizzazione: attiva", "Virtualization: enabled"),
        Some(false) => testo_statico!(
            "Virtualizzazione: non attiva\nConsiglio: attiva VT-x o AMD-V nel BIOS o UEFI.",
            "Virtualization: disabled\nHint: enable VT-x or AMD-V in the BIOS or UEFI.",
        ),
        None => testo_statico!(
            "Virtualizzazione: sconosciuta\nConsiglio: non è stato possibile leggere /proc/cpuinfo.",
            "Virtualization: unknown\nHint: /proc/cpuinfo could not be read.",
        ),
    };
    println!("{virtualizzazione}");
    let kvm = if riepilogo.kvm {
        testo_statico!("KVM: disponibile", "KVM: available")
    } else {
        testo_statico!(
            "KVM: non disponibile\nConsiglio: verifica che /dev/kvm esista e che il tuo utente possa aprirlo (gruppo kvm).",
            "KVM: not available\nHint: check that /dev/kvm exists and that your user can open it (kvm group).",
        )
    };
    println!("{kvm}");
    if let Some((byte, livello)) = riepilogo.ram_byte.zip(riepilogo.ram_livello) {
        let (livello, consiglio) = match livello {
            "insufficiente" => (
                testo_statico!("insufficiente", "insufficient"),
                Some(testo_statico!(
                    "Consiglio: servono almeno 8 GiB di RAM: Windows in macchina virtuale ne usa almeno 4 e il resto serve al sistema.",
                    "Hint: at least 8 GiB of RAM are required: Windows in a virtual machine uses at least 4 and the rest is for the system.",
                )),
            ),
            "sufficiente" => (
                testo_statico!("sufficiente", "sufficient"),
                Some(testo_statico!(
                    "Nota: la RAM basta appena per Windows in macchina virtuale.",
                    "Note: the RAM is just enough for Windows in a virtual machine.",
                )),
            ),
            _ => (testo_statico!("consigliata", "recommended"), None),
        };
        println!(
            "RAM: {} ({livello})",
            dimensione_leggibile(u128::from(byte))
        );
        if let Some(consiglio) = consiglio {
            println!("{consiglio}");
        }
    } else {
        let ram = testo_statico!(
            "RAM: sconosciuta\nConsiglio: non è stato possibile leggere /proc/meminfo.",
            "RAM: unknown\nHint: /proc/meminfo could not be read.",
        );
        println!("{ram}");
    }
    if let Some(byte) = riepilogo.spazio_libero_byte {
        let etichetta = testo_statico!("Spazio libero", "Free space");
        println!("{etichetta}: {}", dimensione_leggibile(byte));
        if byte < SPAZIO_MINIMO {
            let consiglio = testo_statico!(
                "Consiglio: libera almeno 32 GiB nella cartella HOME per Windows in macchina virtuale.",
                "Hint: free at least 32 GiB in the HOME folder for Windows in a virtual machine.",
            );
            println!("{consiglio}");
        }
    } else {
        let spazio = testo_statico!(
            "Spazio libero: sconosciuto\nConsiglio: non è stato possibile controllare lo spazio libero nella cartella HOME.",
            "Free space: unknown\nHint: the free space in the HOME folder could not be checked.",
        );
        println!("{spazio}");
    }
    let mut programmi_mancanti = Vec::new();
    for (_, nome, presente) in riepilogo.programmi.controlli() {
        let esito = if presente {
            testo_statico!("presente", "present")
        } else {
            testo_statico!("non presente", "not present")
        };
        println!("{nome}: {esito}");
        if !presente {
            programmi_mancanti.push(nome);
        }
    }
    if !programmi_mancanti.is_empty() {
        let consiglio = testo!(
            "Consiglio: installa i programmi mancanti: {}.",
            "Hint: install the missing programs: {}.",
            programmi_mancanti.join(", "),
        );
        println!("{consiglio}");
    }
    let nota = testo_statico!(
        "Nota: Windows e la licenza non sono inclusi.",
        "Note: Windows and the license are not included.",
    );
    println!("{nota}");
    let esito = if riepilogo.pronto {
        testo_statico!(
            "Pronto per Windows in macchina virtuale: si",
            "Ready for Windows in a virtual machine: yes",
        )
        .to_owned()
    } else {
        let mancanti: Vec<_> = riepilogo
            .mancanti
            .iter()
            .map(|&id| match id {
                "virtualizzazione" => testo_statico!("virtualizzazione", "virtualization"),
                "spazio" => testo_statico!("spazio", "space"),
                "podman_compose" => testo_statico!("podman_compose", "podman-compose"),
                _ => id,
            })
            .collect();
        testo!(
            "Pronto per Windows in macchina virtuale: no. Manca: {}.",
            "Ready for Windows in a virtual machine: no. Missing: {}.",
            mancanti.join(", "),
        )
    };
    println!("{esito}");
}
