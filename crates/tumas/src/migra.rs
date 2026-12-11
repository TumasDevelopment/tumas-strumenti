use std::{
    env,
    ffi::OsString,
    fs::{self, File, FileTimes, FileType},
    io,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::{self, Command, ExitCode, Stdio},
};

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use serde::Serialize;

use crate::{MODELLO_AIUTO, compat};

#[derive(Subcommand)]
pub(crate) enum Comando {
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas migra trova [--json]"
    )]
    /// Elenca i profili utente di Windows
    Trova {
        /// Stampa l'elenco in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = USO_COPIA
    )]
    /// Copia i file del profilo Windows nelle cartelle utente
    Copia {
        /// Cartella del profilo utente di Windows da copiare
        #[arg(long, value_name = "CARTELLA", help_heading = "Opzioni")]
        da: Option<PathBuf>,
        /// Cartelle da copiare, separate da virgole: scrivania, documenti, immagini, musica, video, scaricati
        #[arg(long, value_name = "ELENCO", help_heading = "Opzioni")]
        cartelle: Option<String>,
        /// Mostra cosa verrebbe copiato senza scrivere nulla
        #[arg(long, help_heading = "Opzioni")]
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
                prova,
                json,
            } => return copia(da.as_deref(), cartelle.as_deref(), prova, json),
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
            for blocco in dischi {
                riepilogo.visita(blocco);
            }
        }
        Err(errore) => {
            eprintln!("Avviso: impossibile leggere i dischi: {errore}");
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
        let testo =
            serde_json::to_string_pretty(&output).context("Impossibile generare l'elenco JSON")?;
        println!("{testo}");
    } else {
        riepilogo.stampa_testo();
    }
    Ok(())
}

impl Riepilogo {
    fn visita(&mut self, blocco: compat::Blocco) {
        if !blocco.ripristino_windows()
            && let Some(tipo) = blocco.fstype
        {
            let percorso = || {
                blocco
                    .path
                    .or(blocco.name)
                    .unwrap_or_else(|| "sconosciuto".into())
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
            self.visita(figlio);
        }
    }

    fn stampa_testo(&self) {
        for partizione in &self.ntfs_montate {
            println!("Partizione NTFS: {}", partizione.montaggio);
            for profilo in &partizione.profili {
                println!("Profilo: {} ({})", profilo.nome, profilo.radice);
                for cartella in &profilo.cartelle {
                    println!(
                        "  {}: {} ({} file, {})",
                        cartella.etichetta,
                        cartella.percorso,
                        cartella.file,
                        compat::dimensione_leggibile(cartella.byte)
                    );
                }
            }
        }
        if self.ntfs_montate.is_empty() {
            println!("Nessuna partizione NTFS montata.");
        } else if self
            .ntfs_montate
            .iter()
            .all(|partizione| partizione.profili.is_empty())
        {
            println!("Nessun profilo utente di Windows trovato.");
        }
        for partizione in &self.ntfs_non_montate {
            println!("Partizione NTFS non montata: {}", partizione.percorso);
            println!(
                "  Aprila in Dolphin oppure montala in sola lettura con: udisksctl mount -b {} -o ro",
                partizione.percorso
            );
        }
        for partizione in &self.bitlocker {
            println!("Partizione BitLocker: {}", partizione.percorso);
            println!("  Sbloccala in Dolphin con la password o la chiave di ripristino.");
        }
        if !self.errori.is_empty() {
            println!("Errori di lettura: {}", self.errori.len());
            for errore in &self.errori {
                eprintln!(
                    "Avviso: impossibile leggere «{}»: {}",
                    errore.percorso, errore.messaggio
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
    "tumas migra copia --da CARTELLA_PROFILO [--cartelle ELENCO] [--prova] [--json]";
const NOMI_CARTELLE: [&str; 6] = [
    "scrivania",
    "documenti",
    "immagini",
    "musica",
    "video",
    "scaricati",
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

fn copia(da: Option<&Path>, cartelle: Option<&str>, prova: bool, json: bool) -> Result<ExitCode> {
    let sorgente = da.with_context(|| format!("Uso: {USO_COPIA}"))?;
    let metadata = fs::metadata(sorgente)
        .with_context(|| format!("Cartella non trovata: {}.", sorgente.display()))?;
    if !metadata.is_dir() {
        bail!("Non è una cartella: {}.", sorgente.display());
    }

    let selezione = seleziona_cartelle(cartelle)?;
    let destinazioni = destinazioni()?;
    let sorgente_assoluta = fs::canonicalize(sorgente)?;
    for &indice in &selezione {
        let destinazione = &destinazioni[indice];
        let assoluta = percorso_assoluto(&std::path::absolute(destinazione)?);
        if assoluta.starts_with(&sorgente_assoluta) {
            bail!(
                "La destinazione «{}» è dentro la cartella di partenza «{}».",
                destinazione.display(),
                sorgente.display()
            );
        }
    }

    let mut riepilogo = RiepilogoCopia {
        prova,
        ..Default::default()
    };
    let mut errori = Vec::new();
    let mut piani = Vec::new();
    for &indice in &selezione {
        let partenza = sorgente.join(CARTELLE_NOTE[indice].0);
        if cartella_reale(&partenza, &mut errori) {
            let destinazione = &destinazioni[indice];
            let piano = PianoCopia::nuovo(partenza, destinazione, &mut riepilogo, &mut errori);
            riepilogo.copiati += piano.file.len() as u64;
            riepilogo.byte += piano.byte;
            piani.push((destinazione, piano));
        }
    }

    let onedrive = sorgente.join("OneDrive");
    let mut etichette_onedrive = Vec::new();
    if CARTELLE_ONEDRIVE
        .iter()
        .any(|&(_, _, indice)| selezione.contains(&indice))
        && cartella_reale(&onedrive, &mut errori)
    {
        let mut coppia_inaccessibile = None;
        for (nome, etichetta, indice) in CARTELLE_ONEDRIVE {
            if !selezione.contains(&indice) || coppia_inaccessibile == Some(indice) {
                continue;
            }
            let percorso = sorgente.join(nome);
            let errori_precedenti = errori.len();
            if cartella_reale(&percorso, &mut errori) {
                riepilogo
                    .onedrive_non_copiate
                    .push(percorso.to_string_lossy().into_owned());
                if !etichette_onedrive.contains(&etichetta) {
                    etichette_onedrive.push(etichetta);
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
            "Avviso: impossibile leggere «{}»: {}",
            errore.percorso, errore.messaggio
        );
    }

    if !prova {
        let mut dispositivi: Vec<(u64, &Path, u128)> = Vec::new();
        for (destinazione, piano) in &piani {
            if piano.file.is_empty() {
                continue;
            }
            crea_cartella(destinazione)?;
            let metadata = fs::metadata(destinazione).map_err(|errore| {
                anyhow::anyhow!(
                    "Impossibile controllare lo spazio libero in «{}»: {errore}",
                    destinazione.display()
                )
            })?;
            let dispositivo = metadata.dev();
            if let Some((_, _, byte)) = dispositivi.iter_mut().find(|(id, _, _)| *id == dispositivo)
            {
                *byte += piano.byte;
            } else {
                dispositivi.push((dispositivo, destinazione, piano.byte));
            }
        }
        for (_, destinazione, byte) in dispositivi {
            let disponibile = compat::spazio_libero(destinazione)?;
            if disponibile < byte {
                bail!(
                    "Spazio insufficiente in «{}»: servono {}, disponibili {}.",
                    destinazione.display(),
                    compat::dimensione_leggibile(byte),
                    compat::dimensione_leggibile(disponibile)
                );
            }
        }
        for (_, piano) in piani {
            piano.esegui(&mut riepilogo);
        }
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&riepilogo)?);
    } else {
        if prova {
            println!("Prova: nessun file viene scritto.");
        }
        let etichetta = if prova { "Da copiare" } else { "Copiati" };
        println!(
            "{etichetta}: {} file, {}",
            riepilogo.copiati,
            compat::dimensione_leggibile(riepilogo.byte)
        );
        println!("Già presenti: {}", riepilogo.gia_presenti);
        println!("Saltati: {}", riepilogo.saltati);
        println!("Errori: {}", riepilogo.errori);
        if !etichette_onedrive.is_empty() {
            println!(
                "Attenzione: le cartelle di OneDrive non vengono copiate: {}",
                etichette_onedrive.join(", ")
            );
            println!("Copiale a mano con Dolphin da {}", onedrive.display());
        }
    }
    Ok(if riepilogo.errori == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn seleziona_cartelle(elenco: Option<&str>) -> Result<Vec<usize>> {
    let Some(elenco) = elenco else {
        return Ok((0..NOMI_CARTELLE.len()).collect());
    };
    let non_valida = |valore: &str| {
        anyhow::anyhow!(
            "Cartella non valida: «{valore}». Valori ammessi: {}.",
            NOMI_CARTELLE.join(", ")
        )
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
        .context("Variabile HOME non impostata.")?;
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

fn tipo_destinazione(percorso: &Path, errori: &mut Vec<ErroreLettura>) -> Option<Option<FileType>> {
    match fs::symlink_metadata(percorso) {
        Err(errore) if errore.kind() == io::ErrorKind::NotFound => Some(None),
        esito => registra(esito, percorso, errori).map(|metadata| Some(metadata.file_type())),
    }
}

impl PianoCopia {
    fn nuovo(
        sorgente: PathBuf,
        destinazione: &Path,
        riepilogo: &mut RiepilogoCopia,
        errori: &mut Vec<ErroreLettura>,
    ) -> Self {
        let mut piano = Self::default();
        let mut da_visitare = vec![(sorgente, destinazione.to_path_buf())];
        while let Some((sorgente, destinazione)) = da_visitare.pop() {
            match tipo_destinazione(&destinazione, errori) {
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
                    match tipo_destinazione(&arrivo, errori) {
                        Some(None) => {
                            if let Some(metadata) = registra(voce.metadata(), &partenza, errori) {
                                piano.byte += u128::from(metadata.len());
                                piano.file.push(FileDaCopiare {
                                    sorgente: partenza,
                                    destinazione: arrivo,
                                    byte: metadata.len(),
                                });
                            }
                        }
                        Some(Some(tipo)) if tipo.is_file() => riepilogo.gia_presenti += 1,
                        Some(Some(_)) => riepilogo.saltati += 1,
                        None => {}
                    }
                } else {
                    riepilogo.saltati += 1;
                }
            }
        }
        piano
    }

    fn esegui(self, riepilogo: &mut RiepilogoCopia) {
        for cartella in self.cartelle {
            if let Err(errore) = crea_cartella(&cartella) {
                riepilogo.errori += 1;
                eprintln!("Avviso: {errore}");
            }
        }
        for file in self.file {
            match copia_file(&file.sorgente, &file.destinazione) {
                Ok(true) => continue,
                Ok(false) => riepilogo.gia_presenti += 1,
                Err(errore) => {
                    riepilogo.errori += 1;
                    eprintln!(
                        "Avviso: impossibile copiare «{}» in «{}»: {errore}",
                        file.sorgente.display(),
                        file.destinazione.display()
                    );
                }
            }
            riepilogo.copiati -= 1;
            riepilogo.byte -= u128::from(file.byte);
        }
    }
}

fn crea_cartella(destinazione: &Path) -> Result<()> {
    fs::create_dir_all(destinazione).map_err(|errore| {
        anyhow::anyhow!(
            "Impossibile creare la cartella «{}»: {errore}",
            destinazione.display()
        )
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
            return Err(io::Error::other("La sorgente non è un file normale."));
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
