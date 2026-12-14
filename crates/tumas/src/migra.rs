use std::{
    collections::HashMap,
    env,
    ffi::OsString,
    fs::{self, DirEntry, File, FileTimes, Metadata},
    io::{self, Read},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::{self, Command, ExitCode, Stdio},
};

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use serde::Serialize;

use crate::{
    MODELLO_AIUTO, compat,
    lingua::{Lingua, lingua, testo, testo_statico},
};

#[derive(Subcommand)]
pub(crate) enum Comando {
    #[command(
        name = "find",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas migrate find [--json]"
    )]
    /// Elenca i profili utente di Windows
    Trova {
        /// Stampa l'elenco in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        name = "copy",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = USO_COPIA
    )]
    /// Copia i file del profilo Windows nelle cartelle utente
    Copia {
        /// Cartella del profilo utente di Windows da copiare
        #[arg(long = "from", value_name = "PROFILE", help_heading = "Opzioni")]
        da: Option<PathBuf>,
        /// Copia anche Scrivania, Documenti e Immagini di OneDrive
        #[arg(long, help_heading = "Opzioni")]
        onedrive: bool,
        /// Cartelle da copiare, separate da virgole: desktop, documents, pictures, music, videos, downloads
        #[arg(long = "folders", value_name = "LIST", help_heading = "Opzioni")]
        cartelle: Option<String>,
        /// Mostra cosa verrebbe copiato senza scrivere nulla
        #[arg(long = "dry-run", help_heading = "Opzioni")]
        prova: bool,
        /// Stampa il riepilogo in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
}

impl Comando {
    pub(crate) fn esegui(self) -> Result<ExitCode> {
        match self {
            Self::Trova { json } => mostra_trova(json)?,
            Self::Copia {
                da,
                cartelle,
                onedrive,
                prova,
                json,
            } => return copia(da.as_deref(), cartelle.as_deref(), onedrive, prova, json),
        }
        Ok(ExitCode::SUCCESS)
    }
}

const PROFILI_ESCLUSI: [&str; 5] = [
    "Default",
    "Default User",
    "All Users",
    "Public",
    "defaultuser0",
];
const CARTELLE_NOTE: [(&str, &str); 6] = [
    ("Desktop", "Scrivania"),
    ("Documents", "Documenti"),
    ("Pictures", "Immagini"),
    ("Music", "Musica"),
    ("Videos", "Video"),
    ("Downloads", "Scaricati"),
];
const CARTELLE_ONEDRIVE: [(&str, &str, usize); 6] = [
    ("OneDrive/Desktop", "OneDrive/Scrivania", 0),
    ("OneDrive/Scrivania", "OneDrive/Scrivania", 0),
    ("OneDrive/Documents", "OneDrive/Documenti", 1),
    ("OneDrive/Documenti", "OneDrive/Documenti", 1),
    ("OneDrive/Pictures", "OneDrive/Immagini", 2),
    ("OneDrive/Immagini", "OneDrive/Immagini", 2),
];

#[derive(Default)]
struct Riepilogo {
    ntfs_montate: Vec<PartizioneMontata>,
    ntfs_non_montate: Vec<PartizioneNtfs>,
    bitlocker: Vec<PartizioneBitLocker>,
    errori: Vec<ErroreLettura>,
}

#[derive(Serialize)]
struct RiepilogoJson<'a> {
    profili: Vec<&'a Profilo>,
    ntfs_non_montate: &'a [PartizioneNtfs],
    bitlocker: &'a [PartizioneBitLocker],
    errori: &'a [ErroreLettura],
}

struct PartizioneMontata {
    montaggio: String,
    profili: Vec<Profilo>,
}

#[derive(Serialize)]
struct PartizioneNtfs {
    percorso: String,
    etichetta: Option<String>,
}

#[derive(Serialize)]
struct PartizioneBitLocker {
    percorso: String,
}

#[derive(Serialize)]
struct Profilo {
    nome: String,
    radice: String,
    cartelle: Vec<Cartella>,
}

#[derive(Serialize)]
struct Cartella {
    nome: &'static str,
    #[serde(skip)]
    etichetta: &'static str,
    percorso: String,
    file: u64,
    byte: u128,
}

#[derive(Serialize)]
struct ErroreLettura {
    percorso: String,
    messaggio: String,
}

fn mostra_trova(json: bool) -> Result<()> {
    let mut riepilogo = Riepilogo::default();
    match compat::leggi_dischi() {
        Ok(dischi) => {
            let percorso_sconosciuto = if json {
                "sconosciuto"
            } else {
                testo_statico!("sconosciuto", "unknown")
            };
            for blocco in dischi {
                riepilogo.visita(blocco, percorso_sconosciuto);
            }
        }
        Err(errore) => {
            eprintln!(
                "{}",
                testo!(
                    "Avviso: impossibile leggere i dischi: {}",
                    "Warning: cannot read the disks: {}",
                    errore
                )
            );
            if !json {
                return Ok(());
            }
        }
    }
    if json {
        let output = RiepilogoJson {
            profili: riepilogo
                .ntfs_montate
                .iter()
                .flat_map(|partizione| &partizione.profili)
                .collect(),
            ntfs_non_montate: &riepilogo.ntfs_non_montate,
            bitlocker: &riepilogo.bitlocker,
            errori: &riepilogo.errori,
        };
        let testo = serde_json::to_string_pretty(&output).context(testo_statico!(
            "Impossibile generare il riepilogo JSON",
            "Cannot generate the JSON summary"
        ))?;
        println!("{testo}");
    } else {
        riepilogo.stampa_testo();
    }
    Ok(())
}

impl Riepilogo {
    fn visita(&mut self, blocco: compat::Blocco, percorso_sconosciuto: &str) {
        if !blocco.ripristino_windows()
            && let Some(tipo) = blocco.fstype
        {
            let percorso = || {
                blocco
                    .path
                    .or(blocco.name)
                    .unwrap_or_else(|| percorso_sconosciuto.into())
            };
            if tipo.eq_ignore_ascii_case("ntfs") {
                let montaggio = blocco
                    .mountpoints
                    .and_then(|punti| punti.into_iter().flatten().find(|punto| !punto.is_empty()));
                if let Some(montaggio) = montaggio {
                    let profili = leggi_profili(Path::new(&montaggio), &mut self.errori);
                    self.ntfs_montate
                        .push(PartizioneMontata { montaggio, profili });
                } else {
                    self.ntfs_non_montate.push(PartizioneNtfs {
                        percorso: percorso(),
                        etichetta: blocco
                            .label
                            .as_deref()
                            .map(str::trim)
                            .filter(|etichetta| !etichetta.is_empty())
                            .map(str::to_owned),
                    });
                }
            } else if tipo.eq_ignore_ascii_case("bitlocker") {
                self.bitlocker.push(PartizioneBitLocker {
                    percorso: percorso(),
                });
            }
        }
        for figlio in blocco.children.into_iter().flatten() {
            self.visita(figlio, percorso_sconosciuto);
        }
    }

    fn stampa_testo(&self) {
        for partizione in &self.ntfs_montate {
            println!(
                "{}",
                testo!(
                    "Partizione NTFS: {}",
                    "NTFS partition: {}",
                    partizione.montaggio
                )
            );
            for profilo in &partizione.profili {
                println!(
                    "{}",
                    testo!(
                        "Profilo: {} ({})",
                        "Profile: {} ({})",
                        profilo.nome,
                        profilo.radice
                    )
                );
                for cartella in &profilo.cartelle {
                    let unita = if lingua() == Lingua::Inglese && cartella.file != 1 {
                        "files"
                    } else {
                        "file"
                    };
                    println!(
                        "  {}: {} ({} {unita}, {})",
                        cartella.etichetta,
                        cartella.percorso,
                        cartella.file,
                        compat::dimensione_leggibile(cartella.byte)
                    );
                }
            }
        }
        if self.ntfs_montate.is_empty() {
            println!(
                "{}",
                testo_statico!(
                    "Nessuna partizione NTFS montata.",
                    "No mounted NTFS partition."
                )
            );
        } else if self
            .ntfs_montate
            .iter()
            .all(|partizione| partizione.profili.is_empty())
        {
            println!(
                "{}",
                testo_statico!(
                    "Nessun profilo utente di Windows trovato.",
                    "No Windows user profile found."
                )
            );
        }
        for partizione in &self.ntfs_non_montate {
            println!(
                "{}",
                testo!(
                    "Partizione NTFS non montata: {}",
                    "NTFS partition not mounted: {}",
                    partizione.percorso
                )
            );
            println!(
                "{}",
                testo!(
                    "  Aprila in Dolphin oppure montala in sola lettura con: udisksctl mount -b {} -o ro",
                    "  Open it in Dolphin or mount it read-only with: udisksctl mount -b {} -o ro",
                    partizione.percorso
                )
            );
        }
        for partizione in &self.bitlocker {
            println!(
                "{}",
                testo!(
                    "Partizione BitLocker: {}",
                    "BitLocker partition: {}",
                    partizione.percorso
                )
            );
            println!(
                "{}",
                testo_statico!(
                    "  Sbloccala in Dolphin con la password o la chiave di ripristino.",
                    "  Unlock it in Dolphin with the password or recovery key."
                )
            );
        }
        if !self.errori.is_empty() {
            println!(
                "{}",
                testo!(
                    "Errori di lettura: {}",
                    "Read errors: {}",
                    self.errori.len()
                )
            );
            for errore in &self.errori {
                eprintln!(
                    "{}",
                    testo!(
                        "Avviso: impossibile leggere «{}»: {}",
                        r#"Warning: cannot read "{}": {}"#,
                        errore.percorso,
                        errore.messaggio
                    )
                );
            }
        }
    }
}

fn leggi_profili(montaggio: &Path, errori: &mut Vec<ErroreLettura>) -> Vec<Profilo> {
    let users = montaggio.join("Users");
    let mut profili = Vec::new();
    if !cartella_reale(&users, errori) {
        return profili;
    }
    let Some(voci) = registra(fs::read_dir(&users), &users, errori) else {
        return profili;
    };
    for voce in voci {
        let Some(voce) = registra(voce, &users, errori) else {
            continue;
        };
        let radice = voce.path();
        let Some(tipo) = registra(voce.file_type(), &radice, errori) else {
            continue;
        };
        let nome = voce.file_name().to_string_lossy().into_owned();
        if tipo.is_dir()
            && !PROFILI_ESCLUSI
                .iter()
                .any(|escluso| nome.eq_ignore_ascii_case(escluso))
        {
            profili.push(Profilo {
                nome,
                radice: radice.to_string_lossy().into_owned(),
                cartelle: leggi_cartelle(&radice, errori),
            });
        }
    }
    profili.sort_by_cached_key(|profilo| (profilo.nome.to_lowercase(), profilo.nome.clone()));
    profili
}

fn leggi_cartelle(radice: &Path, errori: &mut Vec<ErroreLettura>) -> Vec<Cartella> {
    let mut cartelle = Vec::new();
    let onedrive = cartella_reale(&radice.join("OneDrive"), errori);
    for (nome, etichetta) in CARTELLE_NOTE.into_iter().chain(
        CARTELLE_ONEDRIVE
            .into_iter()
            .filter(|_| onedrive)
            .map(|(nome, etichetta, _)| (nome, etichetta)),
    ) {
        let percorso = radice.join(nome);
        if cartella_reale(&percorso, errori) {
            let (file, byte) = conta_file(&percorso, errori);
            let etichetta = match lingua() {
                Lingua::Italiano => etichetta,
                Lingua::Inglese => match nome {
                    "OneDrive/Scrivania" => "OneDrive/Desktop",
                    "OneDrive/Documenti" => "OneDrive/Documents",
                    "OneDrive/Immagini" => "OneDrive/Pictures",
                    _ => nome,
                },
            };
            cartelle.push(Cartella {
                nome,
                etichetta,
                percorso: percorso.to_string_lossy().into_owned(),
                file,
                byte,
            });
        }
    }
    cartelle
}

fn cartella_reale(percorso: &Path, errori: &mut Vec<ErroreLettura>) -> bool {
    match fs::symlink_metadata(percorso) {
        Err(errore) if errore.kind() == io::ErrorKind::NotFound => false,
        esito => registra(esito, percorso, errori).is_some_and(|metadata| metadata.is_dir()),
    }
}

fn conta_file(radice: &Path, errori: &mut Vec<ErroreLettura>) -> (u64, u128) {
    let (mut file, mut byte) = (0, 0);
    let mut cartelle = vec![radice.to_path_buf()];
    while let Some(cartella) = cartelle.pop() {
        let Some(voci) = registra(fs::read_dir(&cartella), &cartella, errori) else {
            continue;
        };
        for voce in voci {
            let Some(voce) = registra(voce, &cartella, errori) else {
                continue;
            };
            let percorso = voce.path();
            let Some(tipo) = registra(voce.file_type(), &percorso, errori) else {
                continue;
            };
            if tipo.is_dir() {
                cartelle.push(percorso);
            } else if tipo.is_file()
                && let Some(metadata) = registra(voce.metadata(), &percorso, errori)
                && metadata.is_file()
            {
                file += 1;
                byte += u128::from(metadata.len());
            }
        }
    }
    (file, byte)
}

fn registra<T>(
    esito: io::Result<T>,
    percorso: &Path,
    errori: &mut Vec<ErroreLettura>,
) -> Option<T> {
    match esito {
        Ok(valore) => Some(valore),
        Err(errore) => {
            errori.push(ErroreLettura {
                percorso: percorso.to_string_lossy().into_owned(),
                messaggio: errore.to_string(),
            });
            None
        }
    }
}

const USO_COPIA: &str =
    "tumas migrate copy --from PROFILE [--onedrive] [--folders LIST] [--dry-run] [--json]";
const NOMI_CARTELLE: [&str; 6] = [
    "desktop",
    "documents",
    "pictures",
    "music",
    "videos",
    "downloads",
];
const CHIAVI_XDG: [&str; 6] = [
    "DESKTOP",
    "DOCUMENTS",
    "PICTURES",
    "MUSIC",
    "VIDEOS",
    "DOWNLOAD",
];

#[derive(Default, Serialize)]
struct RiepilogoCopia {
    copiati: u64,
    gia_presenti: u64,
    saltati: u64,
    errori: usize,
    byte: u128,
    prova: bool,
    onedrive_non_copiate: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    onedrive_solo_cloud: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    onedrive_omonimi: Option<Vec<String>>,
}

#[derive(Default)]
struct PianoCopia {
    cartelle: Vec<PathBuf>,
    file: Vec<FileDaCopiare>,
    byte: u128,
}

struct FileDaCopiare {
    sorgente: PathBuf,
    destinazione: PathBuf,
    byte: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TipoPrevisto {
    File,
    Cartella,
    Libera,
}

fn copia(
    da: Option<&Path>,
    cartelle: Option<&str>,
    copia_onedrive: bool,
    prova: bool,
    json: bool,
) -> Result<ExitCode> {
    let sorgente = da.with_context(|| testo!("Uso: {}", "Usage: {}", USO_COPIA))?;
    let metadata = fs::metadata(sorgente).with_context(|| {
        testo!(
            "Cartella non trovata: {}.",
            "Folder not found: {}.",
            sorgente.display()
        )
    })?;
    if !metadata.is_dir() {
        bail!(testo!(
            "Non è una cartella: {}.",
            "Not a folder: {}.",
            sorgente.display()
        ));
    }

    let selezione = seleziona_cartelle(cartelle)?;
    let destinazioni = destinazioni()?;
    let mut destinazioni_assolute: [PathBuf; 6] = Default::default();
    let sorgente_assoluta = fs::canonicalize(sorgente)?;
    for &indice in &selezione {
        let destinazione = &destinazioni[indice];
        let assoluta = percorso_assoluto(&std::path::absolute(destinazione)?);
        if assoluta.starts_with(&sorgente_assoluta) {
            bail!(testo!(
                "La destinazione «{}» è dentro la cartella di partenza «{}».",
                "The destination \"{}\" is inside the source folder \"{}\".",
                destinazione.display(),
                sorgente.display()
            ));
        }
        destinazioni_assolute[indice] = assoluta;
    }

    let mut riepilogo = RiepilogoCopia {
        prova,
        onedrive_solo_cloud: copia_onedrive.then(Vec::new),
        onedrive_omonimi: copia_onedrive.then(Vec::new),
        ..Default::default()
    };
    let mut errori = Vec::new();
    let mut piani = Vec::new();
    for &indice in &selezione {
        let partenza = sorgente.join(CARTELLE_NOTE[indice].0);
        if cartella_reale(&partenza, &mut errori) {
            let destinazione = &destinazioni[indice];
            let piano =
                PianoCopia::nuovo(partenza, destinazione, None, &mut riepilogo, &mut errori);
            piani.push((indice, piano));
        }
    }

    let onedrive = sorgente.join("OneDrive");
    let mut etichette_onedrive = Vec::new();
    if CARTELLE_ONEDRIVE
        .iter()
        .any(|&(_, _, indice)| selezione.contains(&indice))
        && cartella_reale(&onedrive, &mut errori)
    {
        let mut previste = HashMap::new();
        if copia_onedrive {
            for (indice, piano) in &piani {
                piano.registra_destinazioni(
                    &destinazioni[*indice],
                    &destinazioni_assolute[*indice],
                    &mut previste,
                );
            }
        }
        let mut coppia_inaccessibile = None;
        for (nome, etichetta, indice) in CARTELLE_ONEDRIVE {
            if !selezione.contains(&indice) || coppia_inaccessibile == Some(indice) {
                continue;
            }
            let percorso = sorgente.join(nome);
            let errori_precedenti = errori.len();
            if cartella_reale(&percorso, &mut errori) {
                if copia_onedrive {
                    let destinazione = &destinazioni[indice];
                    let assoluta = &destinazioni_assolute[indice];
                    let piano = PianoCopia::nuovo(
                        percorso,
                        destinazione,
                        Some((assoluta, &previste)),
                        &mut riepilogo,
                        &mut errori,
                    );
                    piano.registra_destinazioni(destinazione, assoluta, &mut previste);
                    piani.push((indice, piano));
                } else {
                    riepilogo
                        .onedrive_non_copiate
                        .push(percorso.to_string_lossy().into_owned());
                    let etichetta = match lingua() {
                        Lingua::Italiano => etichetta.to_owned(),
                        Lingua::Inglese => format!("OneDrive/{}", CARTELLE_NOTE[indice].0),
                    };
                    if !etichette_onedrive.contains(&etichetta) {
                        etichette_onedrive.push(etichetta);
                    }
                }
            } else if errori.len() != errori_precedenti
                && matches!(fs::symlink_metadata(onedrive.join(".")), Err(errore)
                    if errore.kind() == io::ErrorKind::PermissionDenied)
            {
                // Il permesso di attraversare OneDrive manca per entrambi i nomi.
                coppia_inaccessibile = Some(indice);
            }
        }
    }
    riepilogo.errori = errori.len();
    for errore in errori {
        eprintln!(
            "{}",
            testo!(
                "Avviso: impossibile leggere «{}»: {}",
                "Warning: cannot read \"{}\": {}",
                errore.percorso,
                errore.messaggio
            )
        );
    }

    if let Some(percorsi) = &mut riepilogo.onedrive_solo_cloud {
        percorsi.sort();
    }
    if let Some(percorsi) = &mut riepilogo.onedrive_omonimi {
        percorsi.sort();
    }

    if !prova {
        let mut dispositivi: Vec<(u64, &Path, u128)> = Vec::new();
        for (indice, piano) in &piani {
            if piano.file.is_empty() {
                continue;
            }
            let destinazione = &destinazioni[*indice];
            crea_cartella(destinazione)?;
            let metadata =
                fs::metadata(destinazione).map_err(|errore| errore_spazio(destinazione, errore))?;
            let dispositivo = metadata.dev();
            if let Some((_, _, byte)) = dispositivi.iter_mut().find(|(id, _, _)| *id == dispositivo)
            {
                *byte += piano.byte;
            } else {
                dispositivi.push((dispositivo, destinazione, piano.byte));
            }
        }
        for (_, destinazione, byte) in dispositivi {
            let disponibile = spazio_libero(destinazione)?;
            if disponibile < byte {
                bail!(testo!(
                    "Spazio insufficiente in «{}»: servono {}, disponibili {}.",
                    "Insufficient space in \"{}\": {} required, {} available.",
                    destinazione.display(),
                    compat::dimensione_leggibile(byte),
                    compat::dimensione_leggibile(disponibile)
                ));
            }
        }
        for (_, piano) in piani {
            piano.esegui(&mut riepilogo);
        }
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&riepilogo)?);
    } else {
        riepilogo.stampa_testo();
        riepilogo.stampa_avvisi_onedrive();
        if !etichette_onedrive.is_empty() {
            println!(
                "{}",
                testo!(
                    "Attenzione: le cartelle di OneDrive non vengono copiate: {}",
                    "Warning: OneDrive folders are not copied: {}",
                    etichette_onedrive.join(", ")
                )
            );
            println!(
                "{}",
                testo!(
                    "Copiale a mano con Dolphin da {}",
                    "Copy them manually with Dolphin from {}",
                    onedrive.display()
                )
            );
        }
    }
    Ok(if riepilogo.errori == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

impl RiepilogoCopia {
    fn stampa_testo(&self) {
        let etichetta = if self.prova {
            println!(
                "{}",
                testo_statico!(
                    "Prova: nessun file viene scritto.",
                    "Dry run: no files are written."
                )
            );
            testo_statico!("Da copiare", "To copy")
        } else {
            testo_statico!("Copiati", "Copied")
        };
        let unita = if lingua() == Lingua::Inglese && self.copiati != 1 {
            "files"
        } else {
            "file"
        };
        println!(
            "{etichetta}: {} {unita}, {}",
            self.copiati,
            compat::dimensione_leggibile(self.byte)
        );
        println!(
            "{}",
            testo!("Già presenti: {}", "Already present: {}", self.gia_presenti)
        );
        println!("{}", testo!("Saltati: {}", "Skipped: {}", self.saltati));
        println!("{}", testo!("Errori: {}", "Errors: {}", self.errori));
    }

    fn stampa_avvisi_onedrive(&self) {
        if let Some(percorsi) = self
            .onedrive_solo_cloud
            .as_deref()
            .filter(|p| !p.is_empty())
        {
            let (motivo, istruzione) = if percorsi.len() == 1 {
                (
                    testo_statico!("è solo nel cloud", "is only in the cloud"),
                    testo_statico!(
                        "Aprilo in Windows oppure scaricalo dal sito di OneDrive.",
                        "Open it in Windows or download it from the OneDrive website."
                    ),
                )
            } else {
                (
                    testo_statico!("sono solo nel cloud", "are only in the cloud"),
                    testo_statico!(
                        "Aprili in Windows oppure scaricali dal sito di OneDrive.",
                        "Open them in Windows or download them from the OneDrive website."
                    ),
                )
            };
            self.stampa_avviso(percorsi, motivo);
            println!("{istruzione}");
        }
        if let Some(percorsi) = self.onedrive_omonimi.as_deref().filter(|p| !p.is_empty()) {
            let motivo = if percorsi.len() == 1 {
                testo_statico!(
                    "ha lo stesso nome di un altro file",
                    "has the same name as another file"
                )
            } else {
                testo_statico!(
                    "hanno lo stesso nome di un altro file",
                    "have the same name as another file"
                )
            };
            self.stampa_avviso(percorsi, motivo);
        }
    }

    fn stampa_avviso(&self, percorsi: &[String], motivo: &str) {
        let numero = percorsi.len();
        let (unita, esito) = match (self.prova, numero == 1) {
            (true, true) => (
                "file",
                testo_statico!("verrà copiato", "will not be copied"),
            ),
            (true, false) => (
                "files",
                testo_statico!("verranno copiati", "will not be copied"),
            ),
            (false, true) => ("file", testo_statico!("è stato copiato", "was not copied")),
            (false, false) => (
                "files",
                testo_statico!("sono stati copiati", "were not copied"),
            ),
        };
        match lingua() {
            Lingua::Italiano => {
                println!("Attenzione: {numero} file di OneDrive {motivo} e non {esito}:")
            }
            Lingua::Inglese => println!("Warning: {numero} OneDrive {unita} {motivo} and {esito}:"),
        }
        for percorso in percorsi {
            println!("  {percorso}");
        }
    }
}

fn seleziona_cartelle(elenco: Option<&str>) -> Result<Vec<usize>> {
    let Some(elenco) = elenco else {
        return Ok((0..NOMI_CARTELLE.len()).collect());
    };
    let non_valida = |valore: &str| {
        anyhow::anyhow!(testo!(
            "Cartella non valida: «{}». Valori ammessi: {}.",
            "Invalid folder: \"{}\". Allowed values: {}.",
            valore,
            NOMI_CARTELLE.join(", ")
        ))
    };
    let mut selezione = Vec::new();
    for nome in elenco
        .split(',')
        .map(str::trim)
        .filter(|nome| !nome.is_empty())
    {
        let indice = NOMI_CARTELLE
            .iter()
            .position(|&noto| noto == nome)
            .ok_or_else(|| non_valida(nome))?;
        if !selezione.contains(&indice) {
            selezione.push(indice);
        }
    }
    if selezione.is_empty() {
        return Err(non_valida(elenco));
    }
    Ok(selezione)
}

fn xdg_user_dir() -> Command {
    if cfg!(debug_assertions) {
        Command::new(env::var_os("TUMAS_XDG_USER_DIR").unwrap_or_else(|| "xdg-user-dir".into()))
    } else {
        Command::new("xdg-user-dir")
    }
}

fn destinazioni() -> Result<[PathBuf; 6]> {
    let home = env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .context(testo_statico!(
            "Variabile HOME non impostata.",
            "HOME variable is not set."
        ))?;
    Ok(std::array::from_fn(|indice| {
        if let Ok(output) = xdg_user_dir()
            .arg(CHIAVI_XDG[indice])
            .stdin(Stdio::null())
            .output()
            && output.status.success()
            && let Ok(testo) = std::str::from_utf8(&output.stdout)
        {
            let percorso = Path::new(testo.trim());
            if !percorso.as_os_str().is_empty() && percorso != home {
                return percorso.to_path_buf();
            }
        }
        home.join(CARTELLE_NOTE[indice].1)
    }))
}

fn errore_spazio(destinazione: &Path, errore: impl std::fmt::Display) -> anyhow::Error {
    anyhow::anyhow!(testo!(
        "Impossibile controllare lo spazio libero in «{}»: {}",
        "Cannot check free space in \"{}\": {}",
        destinazione.display(),
        errore
    ))
}

fn spazio_libero(destinazione: &Path) -> Result<u128> {
    // L'helper di compat restituisce errori già formattati in italiano.
    if lingua() == Lingua::Italiano {
        return compat::spazio_libero(destinazione);
    }

    let output = compat::comando_sostituibile("TUMAS_DF", "df")
        .args(["--output=avail", "-B1"])
        .arg(destinazione)
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| errore_spazio(destinazione, format!("df is not available: {errore}")))?;
    if !output.status.success() {
        return Err(errore_spazio(
            destinazione,
            compat::descrivi_uscita(output.status, "df"),
        ));
    }
    let testo = String::from_utf8_lossy(&output.stdout);
    let valore = testo
        .lines()
        .map(str::trim)
        .rfind(|riga| !riga.is_empty())
        .unwrap_or_default();
    valore
        .parse::<u64>()
        .map(u128::from)
        .map_err(|_| errore_spazio(destinazione, format!("invalid df response: \"{valore}\".")))
}

fn percorso_assoluto(percorso: &Path) -> PathBuf {
    if let Ok(reale) = fs::canonicalize(percorso) {
        return reale;
    }
    let Some(genitore) = percorso.parent() else {
        return percorso.to_path_buf();
    };
    // Risolve anche i prefissi esistenti di una destinazione ancora da creare.
    let mut reale = percorso_assoluto(genitore);
    match percorso.components().next_back() {
        Some(Component::ParentDir) => {
            reale.pop();
        }
        Some(Component::Normal(nome)) => reale.push(nome),
        _ => {}
    }
    reale
}

fn metadata_destinazione(
    percorso: &Path,
    errori: &mut Vec<ErroreLettura>,
) -> Option<Option<Metadata>> {
    match fs::symlink_metadata(percorso) {
        Err(errore) if errore.kind() == io::ErrorKind::NotFound => Some(None),
        esito => registra(esito, percorso, errori).map(Some),
    }
}

fn destinazione_assoluta(radice: &Path, assoluta: &Path, percorso: &Path) -> PathBuf {
    assoluta.join(
        percorso
            .strip_prefix(radice)
            .expect("percorso nella destinazione"),
    )
}

impl PianoCopia {
    fn nuovo(
        sorgente: PathBuf,
        destinazione: &Path,
        previste: Option<(&Path, &HashMap<PathBuf, TipoPrevisto>)>,
        riepilogo: &mut RiepilogoCopia,
        errori: &mut Vec<ErroreLettura>,
    ) -> Self {
        let mut piano = Self::default();
        let tipo_previsto = |percorso: &Path| {
            previste.map(|(assoluta, mappa)| {
                let chiave = destinazione_assoluta(destinazione, assoluta, percorso);
                mappa.get(&chiave).copied().unwrap_or(TipoPrevisto::Libera)
            })
        };
        let mut da_visitare = vec![(sorgente, destinazione.to_path_buf())];
        while let Some((sorgente, destinazione)) = da_visitare.pop() {
            if tipo_previsto(&destinazione) == Some(TipoPrevisto::File) {
                riepilogo.saltati += 1;
                continue;
            }
            match metadata_destinazione(&destinazione, errori) {
                Some(None) => piano.cartelle.push(destinazione.clone()),
                Some(Some(tipo)) if tipo.is_dir() => {}
                Some(Some(_)) => {
                    riepilogo.saltati += 1;
                    continue;
                }
                None => continue,
            }
            let Some(voci) = registra(fs::read_dir(&sorgente), &sorgente, errori) else {
                continue;
            };
            for voce in voci {
                let Some(voce) = registra(voce, &sorgente, errori) else {
                    continue;
                };
                let nome = voce.file_name();
                if nome.eq_ignore_ascii_case("desktop.ini")
                    || nome.eq_ignore_ascii_case("thumbs.db")
                {
                    riepilogo.saltati += 1;
                    continue;
                }
                let partenza = voce.path();
                let Some(tipo) = registra(voce.file_type(), &partenza, errori) else {
                    continue;
                };
                let arrivo = destinazione.join(nome);
                if tipo.is_dir() {
                    da_visitare.push((partenza, arrivo));
                } else if tipo.is_file() {
                    let Some(byte) = pianifica_file(
                        &voce,
                        &partenza,
                        &arrivo,
                        tipo_previsto(&arrivo),
                        riepilogo,
                        errori,
                    ) else {
                        continue;
                    };
                    piano.byte += u128::from(byte);
                    piano.file.push(FileDaCopiare {
                        sorgente: partenza,
                        destinazione: arrivo,
                        byte,
                    });
                } else {
                    riepilogo.saltati += 1;
                }
            }
        }
        riepilogo.copiati += piano.file.len() as u64;
        riepilogo.byte += piano.byte;
        piano
    }

    fn registra_destinazioni(
        &self,
        radice: &Path,
        assoluta: &Path,
        previste: &mut HashMap<PathBuf, TipoPrevisto>,
    ) {
        for cartella in &self.cartelle {
            let percorso = destinazione_assoluta(radice, assoluta, cartella);
            previste.entry(percorso).or_insert(TipoPrevisto::Cartella);
        }
        for file in &self.file {
            let percorso = destinazione_assoluta(radice, assoluta, &file.destinazione);
            previste.entry(percorso).or_insert(TipoPrevisto::File);
        }
    }

    fn esegui(self, riepilogo: &mut RiepilogoCopia) {
        for cartella in self.cartelle {
            if let Err(errore) = crea_cartella(&cartella) {
                riepilogo.errori += 1;
                eprintln!("{}", testo!("Avviso: {}", "Warning: {}", errore));
            }
        }
        for file in self.file {
            match copia_file(&file.sorgente, &file.destinazione) {
                Ok(true) => continue,
                Ok(false) => riepilogo.gia_presenti += 1,
                Err(errore) => {
                    riepilogo.errori += 1;
                    eprintln!(
                        "{}",
                        testo!(
                            "Avviso: impossibile copiare «{}» in «{}»: {}",
                            "Warning: cannot copy \"{}\" to \"{}\": {}",
                            file.sorgente.display(),
                            file.destinazione.display(),
                            errore
                        )
                    );
                }
            }
            riepilogo.copiati -= 1;
            riepilogo.byte -= u128::from(file.byte);
        }
    }
}

fn pianifica_file(
    voce: &DirEntry,
    partenza: &Path,
    arrivo: &Path,
    previsto: Option<TipoPrevisto>,
    riepilogo: &mut RiepilogoCopia,
    errori: &mut Vec<ErroreLettura>,
) -> Option<u64> {
    let byte_onedrive = if previsto.is_some() {
        let metadata = registra(voce.metadata(), partenza, errori)?;
        if metadata.len() > 0
            && metadata.blocks() == 0
            && registra(contenuto_di_soli_zeri(partenza), partenza, errori)?
        {
            riepilogo
                .onedrive_solo_cloud
                .as_mut()
                .expect("copia OneDrive attiva")
                .push(partenza.to_string_lossy().into_owned());
            return None;
        }
        Some(metadata.len())
    } else {
        None
    };

    let destinazione = metadata_destinazione(arrivo, errori)?;
    if let Some(byte) = byte_onedrive
        && (previsto == Some(TipoPrevisto::File)
            || matches!(&destinazione, Some(metadata)
                if metadata.is_file() && metadata.len() != byte))
    {
        riepilogo
            .onedrive_omonimi
            .as_mut()
            .expect("copia OneDrive attiva")
            .push(partenza.to_string_lossy().into_owned());
        return None;
    }
    match destinazione {
        None if previsto != Some(TipoPrevisto::Cartella) => {
            return byte_onedrive
                .or_else(|| registra(voce.metadata(), partenza, errori).map(|m| m.len()));
        }
        Some(metadata) if metadata.is_file() => riepilogo.gia_presenti += 1,
        _ => riepilogo.saltati += 1,
    }
    None
}

fn contenuto_di_soli_zeri(percorso: &Path) -> io::Result<bool> {
    let mut file = File::open(percorso)?;
    let mut buffer = [0; 8192];
    loop {
        let letti = match file.read(&mut buffer) {
            Err(errore) if errore.kind() == io::ErrorKind::Interrupted => continue,
            esito => esito?,
        };
        if letti == 0 {
            return Ok(true);
        }
        if buffer[..letti].iter().any(|&byte| byte != 0) {
            return Ok(false);
        }
    }
}

fn crea_cartella(destinazione: &Path) -> Result<()> {
    fs::create_dir_all(destinazione).map_err(|errore| {
        anyhow::anyhow!(testo!(
            "Impossibile creare la cartella «{}»: {}",
            "Cannot create the folder \"{}\": {}",
            destinazione.display(),
            errore
        ))
    })
}

// true indica un file copiato, false una destinazione comparsa dopo il piano.
fn copia_file(sorgente: &Path, destinazione: &Path) -> io::Result<bool> {
    let cartella = destinazione.parent().expect("destinazione con cartella");
    let nome = destinazione.file_name().expect("destinazione con nome");
    fs::create_dir_all(cartella)?;
    let pid = process::id();
    let mut contatore = 0;
    let (temporaneo, mut file) = loop {
        let mut nome_temporaneo = OsString::from(".");
        nome_temporaneo.push(nome);
        nome_temporaneo.push(format!(".tumas-{pid}-{contatore}.tmp"));
        let percorso = cartella.join(nome_temporaneo);
        match File::create_new(&percorso) {
            Ok(file) => break (percorso, file),
            Err(errore) if errore.kind() == io::ErrorKind::AlreadyExists => contatore += 1,
            Err(errore) => return Err(errore),
        }
    };
    let esito = (|| {
        let mut origine = File::open(sorgente)?;
        let metadata = origine.metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::other(testo_statico!(
                "La sorgente non è un file normale.",
                "The source is not a regular file."
            )));
        }
        io::copy(&mut origine, &mut file)?;
        if let Ok(data) = metadata.modified() {
            file.set_times(FileTimes::new().set_modified(data))?;
        }
        match fs::symlink_metadata(destinazione) {
            Ok(_) => return Ok(false),
            Err(errore) if errore.kind() == io::ErrorKind::NotFound => {}
            Err(errore) => return Err(errore),
        }
        // Il collegamento pubblica atomicamente il file e fallisce se il nome è già occupato.
        match fs::hard_link(&temporaneo, destinazione) {
            Ok(()) => Ok(true),
            Err(errore) if errore.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(errore)
                if matches!(
                    errore.kind(),
                    io::ErrorKind::Unsupported | io::ErrorKind::PermissionDenied
                ) =>
            {
                // In questo ripiego resta una piccola finestra tra il controllo e la rinomina.
                match fs::symlink_metadata(destinazione) {
                    Ok(_) => Ok(false),
                    Err(errore) if errore.kind() == io::ErrorKind::NotFound => {
                        fs::rename(&temporaneo, destinazione)?;
                        Ok(true)
                    }
                    Err(errore) => Err(errore),
                }
            }
            Err(errore) => Err(errore),
        }
    })();
    let pulizia = match fs::remove_file(&temporaneo) {
        Ok(()) => Ok(()),
        Err(errore) if errore.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(errore) => Err(errore),
    };
    esito.and_then(|copiato| pulizia.map(|()| copiato))
}
