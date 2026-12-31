use std::{
    env,
    ffi::OsStr,
    fs,
    io::{self, BufRead, IsTerminal, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::Value;

use crate::{
    compat::{comando_sostituibile, descrivi_uscita, installato, wine},
    lingua::{testo, testo_statico},
};

const ARCHITETTURE: [&str; 2] = ["x64", "x86"];
const HOST_VC: &str = "https://download.visualstudio.microsoft.com/";
const HOST_DOTNET: &str = "https://builds.dotnet.microsoft.com/";
const RELEASE_DOTNET: &str =
    "https://builds.dotnet.microsoft.com/dotnet/release-metadata/10.0/releases.json";
const MIB: u64 = 1024 * 1024;

#[derive(Clone, Copy)]
enum Componente {
    Vcredist,
    Dotnet,
}

#[derive(Serialize)]
struct Scheda {
    nome: &'static str,
    titolo: &'static str,
    scopo: &'static str,
    #[serde(rename = "dimensione_mb")]
    dimensione: u32,
    licenza: &'static str,
    nota: Option<&'static str>,
}

impl Componente {
    fn scheda(self) -> Scheda {
        match self {
            Self::Vcredist => Scheda {
                nome: "vcredist",
                titolo: "Microsoft Visual C++ v14 Redistributable (x64, x86)",
                scopo: testo_statico!(
                    "programmi scritti con Visual C++ 2017 e successivi",
                    "programs written with Visual C++ 2017 and later"
                ),
                dimensione: 26,
                licenza: "https://aka.ms/VCRedistLicense",
                nota: None,
            },
            Self::Dotnet => Scheda {
                nome: "dotnet",
                titolo: "Microsoft .NET Desktop Runtime 10 (x64, x86)",
                scopo: testo_statico!(
                    "programmi Windows che usano .NET 10",
                    "Windows programs that use .NET 10"
                ),
                dimensione: 116,
                licenza: "https://dotnet.microsoft.com/en-us/dotnet_library_license.htm",
                nota: Some(testo_statico!(
                    "Secondo la licenza, il software può raccogliere dati d'uso e inviarli a Microsoft.",
                    "Under the license, the software may collect usage data and send it to Microsoft."
                )),
            },
        }
    }

    fn file(self) -> [String; 2] {
        let nome = self.scheda().nome;
        ARCHITETTURE.map(|arch| format!("{nome}-{arch}.exe"))
    }
}

const COMPONENTI: [Componente; 2] = [Componente::Vcredist, Componente::Dotnet];

#[derive(Serialize)]
struct Elenco {
    destinazione: String,
    componenti: [Scheda; COMPONENTI.len()],
}

pub(crate) fn esegui(componenti: &[String], accetta_licenza: bool, json: bool) -> Result<ExitCode> {
    let nomi = COMPONENTI.map(|componente| componente.scheda().nome);
    for nome in componenti {
        ensure!(
            nomi.contains(&nome.as_str()),
            testo!(
                "Componente sconosciuto «{nome}». Componenti validi: {validi}.",
                "Unknown component \"{nome}\". Valid components: {validi}.",
                nome = nome,
                validi = nomi.join(", ")
            )
        );
    }

    if json {
        ensure!(
            componenti.is_empty() && !accetta_licenza,
            testo_statico!(
                "--json mostra solo l'elenco: non si usa con componenti o --accept-license.",
                "--json only shows the list: it cannot be used with components or --accept-license."
            )
        );
        let elenco = Elenco {
            destinazione: percorso_installazione(),
            componenti: COMPONENTI.map(Componente::scheda),
        };
        println!("{}", serde_json::to_string_pretty(&elenco)?);
        return Ok(ExitCode::SUCCESS);
    }

    if componenti.is_empty() {
        ensure!(
            !accetta_licenza,
            testo_statico!(
                "--accept-license richiede almeno un componente.",
                "--accept-license requires at least one component."
            )
        );
        mostra(&COMPONENTI, None);
        println!(
            "{}",
            testo_statico!(
                "Per installare un componente: tumas compat add COMPONENTE",
                "To install a component: tumas compat add COMPONENT"
            )
        );
        return Ok(ExitCode::SUCCESS);
    }

    let scelti: Vec<_> = COMPONENTI
        .into_iter()
        .filter(|componente| {
            let nome = componente.scheda().nome;
            componenti.iter().any(|scelto| scelto == nome)
        })
        .collect();
    let uid = fs::metadata("/proc/self")
        .context(testo_statico!(
            "Impossibile leggere l'utente di /proc/self.",
            "Cannot read the user ID from /proc/self."
        ))?
        .uid();
    verifica_utente(uid)?;
    verifica_wine()?;
    if installato("com.usebottles.bottles") {
        eprintln!(
            "{}",
            testo_statico!(
                "Bottles è installato. tumas compat run apre i programmi con Bottles, che usa le proprie librerie. Questi componenti valgono solo per Wine di sistema.",
                "Bottles is installed. tumas compat run opens programs with Bottles, which uses its own libraries. These components apply only to system Wine."
            )
        );
    }

    mostra(&scelti, Some(&percorso_installazione()));
    if !accetta_licenza && !chiedi_consenso()? {
        println!(
            "{}",
            testo_statico!("Installazione annullata.", "Installation cancelled.")
        );
        return Ok(ExitCode::FAILURE);
    }

    let temporanea = Temporanea::nuova()?;
    for &componente in &scelti {
        scarica_componente(componente, &temporanea.0)?;
    }
    installa(&scelti, &temporanea.0)?;
    println!(
        "{}",
        testo_statico!(
            "Componenti installati. Chiudi e riapri i programmi Windows già aperti.",
            "Components installed. Close and reopen any Windows programs that are already running."
        )
    );
    Ok(ExitCode::SUCCESS)
}

fn verifica_utente(uid: u32) -> Result<()> {
    ensure!(
        uid != 0,
        testo_statico!(
            "Esegui il comando come utente normale. I componenti vanno nella cartella dell'utente.",
            "Run this command as a regular user. The components belong in the user's folder."
        )
    );
    Ok(())
}

fn verifica_wine() -> Result<()> {
    let output = wine().arg("--version").output().context(testo_statico!(
        "Impossibile eseguire wine --version. Verifica che Wine di sistema sia installato.",
        "Cannot run wine --version. Check that system Wine is installed."
    ))?;
    ensure!(
        output.status.success(),
        testo!(
            "Impossibile leggere la versione di Wine: {dettaglio}",
            "Cannot read the Wine version: {dettaglio}",
            dettaglio = descrivi_uscita(output.status, "wine")
        )
    );
    Ok(())
}

fn percorso_installazione() -> String {
    env::var_os("WINEPREFIX")
        .filter(|valore| !valore.is_empty())
        .map_or_else(
            || "~/.wine".into(),
            |valore| valore.to_string_lossy().into_owned(),
        )
}

fn mostra(componenti: &[Componente], destinazione: Option<&str>) {
    for &componente in componenti {
        let scheda = componente.scheda();
        println!("{}", scheda.nome);
        if destinazione.is_some() {
            let etichetta = testo_statico!("Scarica", "Downloads");
            println!("  {etichetta}: {}", componente.file().join(", "));
        } else {
            let nome = testo_statico!("Nome", "Name");
            let scopo = testo_statico!("A cosa serve", "Purpose");
            println!("  {nome}: {}\n  {scopo}: {}", scheda.titolo, scheda.scopo);
        }
        let dimensione = testo_statico!("Dimensione: circa", "Size: about");
        let provenienza = testo_statico!("Provenienza", "Source");
        println!(
            "  {dimensione} {} MB\n  {provenienza}: Microsoft",
            scheda.dimensione
        );
        if let Some(percorso) = destinazione {
            let etichetta = testo_statico!("Installa in", "Installs in");
            println!("  {etichetta}: {percorso}");
        }
        let licenza = testo_statico!("Licenza", "License");
        println!("  {licenza}: {}", scheda.licenza);
        if let Some(nota) = scheda.nota {
            let etichetta = testo_statico!("Nota", "Note");
            println!("  {etichetta}: {nota}");
        }
        if destinazione.is_some() {
            let configurazione = match componente {
                Componente::Vcredist => testo_statico!(
                    "Imposta Wine per preferire queste librerie alle proprie.",
                    "Sets Wine to prefer these libraries over its own."
                ),
                Componente::Dotnet => testo_statico!(
                    "Imposta Wine per .NET e usa Liberation Sans al posto di Arial, se manca.",
                    "Sets up Wine for .NET and uses Liberation Sans in place of Arial if it is missing."
                ),
            };
            println!("  {configurazione}");
        }
        println!();
    }
}

fn chiedi_consenso() -> Result<bool> {
    let stdin = io::stdin();
    ensure!(
        stdin.is_terminal(),
        testo_statico!(
            "Per accettare le licenze senza un terminale, usa --accept-license.",
            "To accept the licenses without a terminal, use --accept-license."
        )
    );
    print!(
        "{}",
        testo_statico!(
            "Accetti le licenze e vuoi installare? [s/N] ",
            "Do you accept the licenses and want to install? [y/N] "
        )
    );
    io::stdout().flush().context(testo_statico!(
        "Impossibile mostrare la domanda.",
        "Cannot display the prompt."
    ))?;
    let mut risposta = Vec::new();
    stdin
        .lock()
        .read_until(b'\n', &mut risposta)
        .context(testo_statico!(
            "Impossibile leggere la risposta.",
            "Cannot read the answer."
        ))?;
    let riga = risposta.strip_suffix(b"\n").unwrap_or_default();
    Ok(std::str::from_utf8(riga).is_ok_and(risposta_accettata))
}

fn risposta_accettata(risposta: &str) -> bool {
    matches!(
        risposta.trim().to_lowercase().as_str(),
        "s" | "si" | "sì" | "y" | "yes"
    )
}

struct Temporanea(PathBuf);

impl Temporanea {
    fn nuova() -> Result<Self> {
        let errore = testo_statico!(
            "Impossibile creare la cartella temporanea.",
            "Cannot create the temporary directory."
        );
        let output = Command::new("mktemp").arg("-d").output().context(errore)?;
        ensure!(output.status.success(), "{errore}");
        let percorso = output.stdout.strip_suffix(b"\n").unwrap_or(&output.stdout);
        ensure!(!percorso.is_empty(), "{errore}");
        let cartella = Self(PathBuf::from(OsStr::from_bytes(percorso)));
        fs::set_permissions(&cartella.0, fs::Permissions::from_mode(0o700)).context(errore)?;
        Ok(cartella)
    }
}

impl Drop for Temporanea {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn indirizzo_valido(indirizzo: &str) -> bool {
    indirizzo.starts_with("https://")
        && indirizzo
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._/:".contains(&byte))
}

fn impronta_valida(impronta: &str, lunghezza: usize) -> bool {
    impronta.len() == lunghezza && impronta.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn curl() -> Command {
    let mut comando = comando_sostituibile("TUMAS_CURL", "curl");
    comando
        .args([
            "--disable",
            "--silent",
            "--show-error",
            "--fail",
            "--proto",
            "=https",
            "--connect-timeout",
            "30",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::inherit());
    comando
}

fn indirizzo_vc(arch: &str) -> Result<String> {
    let output = curl()
        .args([
            "--head",
            "--location",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--max-time",
            "60",
            "--output",
            "/dev/null",
            "--write-out",
            "%{url_effective}",
            "--",
        ])
        .arg(format!("https://aka.ms/vc14/vc_redist.{arch}.exe"))
        .output()
        .context(testo_statico!(
            "Impossibile eseguire curl.",
            "Cannot run curl."
        ))?;
    ensure!(
        output.status.success(),
        "{}",
        descrivi_uscita(output.status, "curl")
    );
    let indirizzo = String::from_utf8(output.stdout).unwrap_or_default();
    ensure!(
        indirizzo_valido(&indirizzo) && indirizzo.starts_with(HOST_VC),
        testo_statico!(
            "Indirizzo finale di VC Redist non valido.",
            "Invalid final URL for VC Redist."
        )
    );
    Ok(indirizzo)
}

fn impronta_vc(indirizzo: &str) -> Result<&str> {
    let impronta = indirizzo
        .rsplit_once('/')
        .filter(|(_, file)| !file.is_empty())
        .and_then(|(percorso, _)| percorso.rsplit('/').next())
        .filter(|impronta| impronta_valida(impronta, 64));
    impronta.context(testo_statico!(
        "Impronta SHA-256 assente o non valida nell'indirizzo di VC Redist.",
        "Missing or invalid SHA-256 hash in the VC Redist URL."
    ))
}

fn release_dotnet(cartella: &Path) -> Result<Value> {
    let file = cartella.join("releases.json");
    scarica(RELEASE_DOTNET, &file, "60", 10 * MIB)?;
    let dati = fs::read(file).context(testo_statico!(
        "Impossibile leggere releases.json.",
        "Cannot read releases.json."
    ))?;
    serde_json::from_slice(&dati).ok().context(testo_statico!(
        "JSON delle versioni di .NET non valido.",
        "Invalid .NET release JSON."
    ))
}

fn file_dotnet<'a>(release: &'a Value, arch: &str) -> Result<(&'a str, &'a str)> {
    let nome = format!("windowsdesktop-runtime-win-{arch}.exe");
    let file = (|| {
        let ultima = release["latest-release"].as_str()?;
        let versione = release["releases"]
            .as_array()?
            .iter()
            .find(|versione| versione["release-version"].as_str() == Some(ultima))?;
        versione["windowsdesktop"]["files"]
            .as_array()?
            .iter()
            .find(|file| file["name"].as_str() == Some(nome.as_str()))
    })()
    .with_context(|| {
        testo!(
            "File {nome} non trovato nell'ultima versione di .NET.",
            "File {nome} not found in the latest .NET release.",
            nome = nome
        )
    })?;
    let indirizzo = file["url"].as_str().unwrap_or_default();
    ensure!(
        indirizzo_valido(indirizzo) && indirizzo.starts_with(HOST_DOTNET),
        testo_statico!("Indirizzo di .NET non valido.", "Invalid .NET URL.")
    );
    let impronta = file["hash"].as_str().unwrap_or_default();
    ensure!(
        impronta_valida(impronta, 128),
        testo_statico!(
            "Impronta SHA-512 di .NET assente o non valida.",
            "Missing or invalid .NET SHA-512 hash."
        )
    );
    Ok((indirizzo, impronta))
}

fn scarica_componente(componente: Componente, cartella: &Path) -> Result<()> {
    let nomi = componente.file();
    match componente {
        Componente::Vcredist => {
            for (nome, arch) in nomi.iter().zip(ARCHITETTURE) {
                println!(
                    "{}",
                    testo!(
                        "Scaricamento di {nome}…",
                        "Downloading {nome}…",
                        nome = nome
                    )
                );
                let file = cartella.join(nome);
                let indirizzo = indirizzo_vc(arch)?;
                let impronta = impronta_vc(&indirizzo)?;
                scarica(&indirizzo, &file, "1800", 64 * MIB)?;
                verifica_impronta(&file, impronta, "TUMAS_SHA256SUM", "sha256sum")?;
            }
        }
        Componente::Dotnet => {
            let release = release_dotnet(cartella)?;
            for (nome, arch) in nomi.iter().zip(ARCHITETTURE) {
                println!(
                    "{}",
                    testo!(
                        "Scaricamento di {nome}…",
                        "Downloading {nome}…",
                        nome = nome
                    )
                );
                let file = cartella.join(nome);
                let (indirizzo, impronta) = file_dotnet(&release, arch)?;
                scarica(indirizzo, &file, "1800", 128 * MIB)?;
                verifica_impronta(&file, impronta, "TUMAS_SHA512SUM", "sha512sum")?;
            }
        }
    }
    Ok(())
}

fn scarica(indirizzo: &str, file: &Path, secondi: &str, limite: u64) -> Result<()> {
    let stato = curl()
        .args([
            "--max-time",
            secondi,
            "--max-filesize",
            &limite.to_string(),
            "--output",
        ])
        .arg(file)
        .args(["--", indirizzo])
        .status()
        .context(testo_statico!(
            "Impossibile eseguire curl.",
            "Cannot run curl."
        ))?;
    ensure!(stato.success(), "{}", descrivi_uscita(stato, "curl"));
    let nome = file.file_name().unwrap_or_default().to_string_lossy();
    let dimensione = fs::metadata(file)
        .with_context(|| {
            testo!(
                "Impossibile leggere il file scaricato {nome}.",
                "Cannot read downloaded file {nome}.",
                nome = nome
            )
        })?
        .len();
    ensure!(
        dimensione <= limite,
        testo!(
            "Il file {nome} supera il limite di {limite} byte.",
            "File {nome} exceeds the limit of {limite} bytes.",
            nome = nome,
            limite = limite
        )
    );
    Ok(())
}

fn verifica_impronta(file: &Path, attesa: &str, variabile: &str, programma: &str) -> Result<()> {
    let nome = file.file_name().unwrap_or_default().to_string_lossy();
    let risultato = comando_sostituibile(variabile, programma)
        .arg("--")
        .arg(file)
        .output()
        .with_context(|| {
            testo!(
                "Impossibile eseguire {programma} per {nome}.",
                "Cannot run {programma} for {nome}.",
                programma = programma,
                nome = nome
            )
        })?;
    ensure!(
        risultato.status.success(),
        "{}",
        descrivi_uscita(risultato.status, programma)
    );
    let stdout = &risultato.stdout;
    // sha*sum antepone una barra inversa quando deve proteggere il nome del file.
    let impronta = stdout
        .strip_prefix(b"\\")
        .unwrap_or(stdout)
        .split(|byte| byte.is_ascii_whitespace())
        .next();
    ensure!(
        impronta.is_some_and(|impronta| impronta.eq_ignore_ascii_case(attesa.as_bytes())),
        testo!(
            "Impronta non corrispondente per {nome}.",
            "Hash mismatch for {nome}.",
            nome = nome
        )
    );
    Ok(())
}

fn installa(componenti: &[Componente], cartella: &Path) -> Result<()> {
    let mut completati = Vec::new();
    for &componente in componenti {
        for nome in componente.file() {
            installa_file(cartella, &nome).map_err(|errore| {
                let messaggio = testo!(
                    "Installazione di {nome} non riuscita: {errore}",
                    "Installation of {nome} failed: {errore}",
                    nome = nome,
                    errore = errore
                );
                errore_con_file(messaggio, &completati)
            })?;
            completati.push(nome);
        }
        configura(cartella, componente).map_err(|errore| {
            let messaggio = testo!(
                "Configurazione di Wine per {nome} non riuscita: {errore}",
                "Wine configuration for {nome} failed: {errore}",
                nome = componente.scheda().nome,
                errore = errore
            );
            errore_con_file(messaggio, &completati)
        })?;
    }
    Ok(())
}

fn errore_con_file(messaggio: String, completati: &[String]) -> anyhow::Error {
    let elenco = if completati.is_empty() {
        testo!("nessuno", "none")
    } else {
        completati.join(", ")
    };
    let stato = testo!(
        "File già installati in questa esecuzione: {elenco}.",
        "Files already installed in this run: {elenco}.",
        elenco = elenco
    );
    anyhow::anyhow!("{messaggio}\n{stato}")
}

fn installa_file(cartella: &Path, nome: &str) -> Result<()> {
    println!(
        "{}",
        testo!(
            "Installazione di {nome}…",
            "Installing {nome}…",
            nome = nome
        )
    );
    let mut comando = wine_senza_input();
    comando
        .arg(cartella.join(nome))
        .args(["/install", "/quiet", "/norestart"]);
    let codice = esegui_wine(
        comando,
        cartella,
        nome,
        &[0, 102, 194],
        testo_statico!("Impossibile eseguire Wine.", "Cannot run Wine."),
    )?;
    if codice == 102 {
        println!(
            "{}",
            testo!(
                "{nome}: era già presente una versione più recente.",
                "{nome}: a newer version was already installed.",
                nome = nome
            )
        );
    }
    Ok(())
}

fn configura(cartella: &Path, componente: Componente) -> Result<()> {
    let nome = componente.scheda().nome;
    println!(
        "{}",
        testo!(
            "Configurazione di Wine per {nome}…",
            "Configuring Wine for {nome}…",
            nome = nome
        )
    );
    match componente {
        Componente::Vcredist => {
            let chiave = r"HKCU\Software\Wine\DllOverrides";
            for dll in [
                "concrt140",
                "msvcp140",
                "msvcp140_1",
                "msvcp140_2",
                "msvcp140_atomic_wait",
                "msvcp140_codecvt_ids",
                "vcamp140",
                "vccorlib140",
                "vcomp140",
                "vcruntime140",
                "vcruntime140_1",
                "vcruntime140_threads",
            ] {
                reg_add(cartella, chiave, dll, "native,builtin")?;
            }
        }
        Componente::Dotnet => {
            reg_add(
                cartella,
                r"HKCU\Environment",
                "DOTNET_SYSTEM_GLOBALIZATION_USENLS",
                "1",
            )?;
            let caratteri = r"HKCU\Software\Wine\Fonts\Replacements";
            if !reg_query(caratteri, "Arial")? {
                reg_add(cartella, caratteri, "Arial", "Liberation Sans")?;
            }
        }
    }
    Ok(())
}

fn wine_senza_input() -> Command {
    let mut comando = wine();
    if std::env::var_os("WINEDEBUG").is_none() {
        comando.env("WINEDEBUG", "-all");
    }
    comando.stdin(Stdio::null());
    comando
}

fn esegui_wine(
    mut comando: Command,
    cartella: &Path,
    nome: &str,
    codici: &[i32],
    errore_avvio: &'static str,
) -> Result<i32> {
    let percorso = cartella.join(format!("{nome}.stderr"));
    let cattura = env::var_os("WINEDEBUG").is_none();
    if cattura {
        // I processi lasciati da Wine possono tenere aperta una pipe e bloccare l'attesa.
        let file = fs::File::create(&percorso).context(testo_statico!(
            "Impossibile creare il file per lo stderr di Wine.",
            "Cannot create the file for Wine's stderr."
        ))?;
        comando.stderr(Stdio::from(file));
    }
    let stato = comando.status().context(errore_avvio)?;
    if let Some(codice) = stato.code().filter(|codice| codici.contains(codice)) {
        return Ok(codice);
    }
    if cattura && let Ok(mut file) = fs::File::open(percorso) {
        let _ = io::copy(&mut file, &mut io::stderr().lock());
    }
    anyhow::bail!(descrivi_uscita(stato, "wine"));
}

fn reg() -> Command {
    let mut comando = wine_senza_input();
    comando.arg("reg").stdout(Stdio::null());
    comando
}

fn reg_add(cartella: &Path, chiave: &str, nome: &str, valore: &str) -> Result<()> {
    let mut comando = reg();
    comando.args([
        "add", chiave, "/v", nome, "/t", "REG_SZ", "/d", valore, "/f",
    ]);
    esegui_wine(
        comando,
        cartella,
        nome,
        &[0],
        testo_statico!(
            "Impossibile eseguire wine reg add.",
            "Cannot run wine reg add."
        ),
    )?;
    Ok(())
}

fn reg_query(chiave: &str, nome: &str) -> Result<bool> {
    let stato = reg()
        .args(["query", chiave, "/v", nome])
        .stderr(Stdio::null())
        .status()
        .context(testo_statico!(
            "Impossibile eseguire wine reg query.",
            "Cannot run wine reg query."
        ))?;
    match stato.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => anyhow::bail!(descrivi_uscita(stato, "wine")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accetta_solo_le_risposte_affermative_previste() {
        for risposta in ["s", "si", "sì", "y", "yes", "S", "SI", "SÌ", "Y", "YES\n"] {
            assert!(risposta_accettata(risposta), "{risposta:?}");
        }
        for risposta in ["", "\n", "no", "n", "ok", "sĭ", "sì grazie", "yes!"] {
            assert!(!risposta_accettata(risposta), "{risposta:?}");
        }
    }

    #[test]
    fn rifiuta_uid_zero() {
        assert!(verifica_utente(0).is_err());
        assert!(verifica_utente(1000).is_ok());
    }

    #[test]
    fn controlla_indirizzo_e_impronta() {
        assert!(indirizzo_valido("https://microsoft.com/a-._/0123"));
        for c in [' ', '@', '?', '%', '\n', '\0', 'è', '\\', '#'] {
            assert!(!indirizzo_valido(&format!("https://microsoft.com/{c}")));
        }
        assert!(!indirizzo_valido("http://microsoft.com/file"));
        for lunghezza in [64, 128] {
            assert!(impronta_valida(&"aB01".repeat(lunghezza / 4), lunghezza));
            assert!(!impronta_valida(&"a".repeat(lunghezza - 1), lunghezza));
            assert!(!impronta_valida(&"g".repeat(lunghezza), lunghezza));
        }
    }
}
