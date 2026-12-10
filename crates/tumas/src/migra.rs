use std::{fs, io, path::Path, process::ExitCode};

use anyhow::{Context, Result};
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
}

impl Comando {
    pub(crate) fn esegui(self) -> Result<ExitCode> {
        match self {
            Self::Trova { json } => mostra_trova(json)?,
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
const CARTELLE_ONEDRIVE: [(&str, &str); 3] = [
    ("OneDrive/Desktop", "OneDrive/Scrivania"),
    ("OneDrive/Documents", "OneDrive/Documenti"),
    ("OneDrive/Pictures", "OneDrive/Immagini"),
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
        if let Some(tipo) = blocco.fstype {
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
    for (nome, etichetta) in CARTELLE_NOTE
        .into_iter()
        .chain(CARTELLE_ONEDRIVE.into_iter().filter(|_| onedrive))
    {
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
