use std::{
    env,
    fmt::Write as _,
    fs::{self, File, OpenOptions, Permissions},
    io::{self, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    process::{Command, ExitCode, Output, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};

use crate::{
    compat::{comando_sostituibile, descrivi_uscita, percorso},
    lingua::{testo, testo_statico},
    oscura::{Segreti, analizza_nmcli, analizza_passwd, oscura},
};

pub(crate) fn esegui(output: Option<&Path>) -> Result<ExitCode> {
    let tempo_massimo = Duration::from_secs(
        env::var("TUMAS_REPORT_TEMPO_MAX")
            .ok()
            .and_then(|valore| valore.parse::<u64>().ok())
            .filter(|&secondi| secondi > 0)
            .unwrap_or(30),
    );
    let data = data(tempo_massimo)?;
    let predefinito;
    let file = match output {
        Some(file) => file,
        None => {
            let home = env::var_os("HOME")
                .filter(|home| !home.is_empty())
                .with_context(|| testo!("HOME non impostata", "HOME is not set"))?;
            predefinito = Path::new(&home).join(format!("tumas-report-{data}.txt"));
            &predefinito
        }
    };
    let nome = file.display();
    let aperto = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file);
    let aperto = match aperto {
        Ok(aperto) => aperto,
        Err(errore) if errore.kind() == io::ErrorKind::AlreadyExists => bail!(testo!(
            "Il file «{nome}» esiste già. Usa --output per scegliere un altro nome.",
            r#"The file "{nome}" already exists. Use --output to choose another name."#,
            nome = nome
        )),
        Err(errore) => bail!(testo!(
            "Impossibile creare il file «{nome}»: {errore}",
            r#"Cannot create the file "{nome}": {errore}"#,
            nome = nome,
            errore = errore
        )),
    };

    if let Err(errore) = scrivi(aperto, &data, tempo_massimo) {
        let errore = match fs::remove_file(file) {
            Ok(()) => errore.to_string(),
            Err(rimozione) if rimozione.kind() == io::ErrorKind::NotFound => errore.to_string(),
            Err(rimozione) => testo!(
                "{errore}. Impossibile rimuovere il file incompleto: {rimozione}",
                "{errore}. Cannot remove the incomplete file: {rimozione}",
                errore = errore,
                rimozione = rimozione
            ),
        };
        bail!(testo!(
            "Impossibile scrivere il file «{nome}»: {errore}",
            r#"Cannot write the file "{nome}": {errore}"#,
            nome = nome,
            errore = errore
        ));
    }
    println!(
        "{}",
        testo!(
            "Report scritto in: {nome}\nNon è stato inviato nulla.\nRileggilo prima di condividerlo.",
            "Report written to: {nome}\nNothing was sent.\nRead it before sharing it.",
            nome = nome
        )
    );
    Ok(ExitCode::SUCCESS)
}

fn scrivi(mut file: File, data: &str, tempo_massimo: Duration) -> io::Result<()> {
    file.set_permissions(Permissions::from_mode(0o600))?;
    file.write_all(raccogli(data, tempo_massimo).as_bytes())?;
    file.sync_all()
}

struct EsitoComando {
    output: Output,
    interrotto: Option<u64>,
}

enum Pezzo {
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
}

fn leggi_flusso(
    mut tubo: impl Read + Send + 'static,
    pezzo: fn(Vec<u8>) -> Pezzo,
    invia: mpsc::Sender<io::Result<Pezzo>>,
) -> io::Result<()> {
    thread::Builder::new().spawn(move || {
        let mut buffer = [0; 8192];
        loop {
            match tubo.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    if invia.send(Ok(pezzo(buffer[..n].to_vec()))).is_err() {
                        break;
                    }
                }
                Err(errore) if errore.kind() == io::ErrorKind::Interrupted => continue,
                Err(errore) => {
                    let _ = invia.send(Err(errore));
                    break;
                }
            }
        }
    })?;
    Ok(())
}

fn esegui_comando(comando: &mut Command, tempo_massimo: Duration) -> io::Result<EsitoComando> {
    let mut figlio = comando
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let inizio = Instant::now();
    let (invia, ricevi) = mpsc::channel();
    let stdout = figlio.stdout.take().unwrap();
    let stderr = figlio.stderr.take().unwrap();
    let stato: io::Result<_> = (|| {
        leggi_flusso(stdout, Pezzo::Stdout, invia.clone())?;
        leggi_flusso(stderr, Pezzo::Stderr, invia)?;
        loop {
            if let Some(stato) = figlio.try_wait()? {
                return Ok(Some(stato));
            }
            let rimanente = tempo_massimo.saturating_sub(inizio.elapsed());
            if rimanente.is_zero() {
                return Ok(None);
            }
            thread::sleep(rimanente.min(Duration::from_millis(10)));
        }
    })();
    let (status, interrotto) = match stato {
        Ok(Some(stato)) => (stato, None),
        esito => {
            let _ = figlio.kill();
            let attesa = figlio.wait();
            esito?;
            (attesa?, Some(tempo_massimo.as_secs()))
        }
    };

    // Un discendente può tenere aperti i tubi dopo la fine del comando.
    let inizio = Instant::now();
    let margine = Duration::from_secs(1);
    let mut output = Output {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
    };
    while let Some(rimanente) = margine.checked_sub(inizio.elapsed()) {
        match ricevi.recv_timeout(rimanente) {
            Ok(Ok(Pezzo::Stdout(byte))) => output.stdout.extend(byte),
            Ok(Ok(Pezzo::Stderr(byte))) => output.stderr.extend(byte),
            Ok(Err(errore)) if interrotto.is_none() => return Err(errore),
            Ok(Err(_)) => {}
            Err(_) => break,
        }
    }
    Ok(EsitoComando { output, interrotto })
}

fn sistema(
    variabile: &str,
    nome: &str,
    argomenti: &[&str],
    tempo_massimo: Duration,
) -> io::Result<EsitoComando> {
    let mut comando = comando_sostituibile(variabile, nome);
    comando.args(argomenti).env("LC_ALL", "C.UTF-8");
    esegui_comando(&mut comando, tempo_massimo)
}

fn data(tempo_massimo: Duration) -> Result<String> {
    let output = sistema("TUMAS_DATE", "date", &["+%Y%m%d-%H%M%S"], tempo_massimo)
        .map_err(|errore| errore.to_string())
        .and_then(|esito| {
            let output = esito.output;
            if let Some(secondi) = esito.interrotto {
                Err(testo!(
                    "il comando date non ha risposto entro {n} secondi.",
                    "the date command did not respond within {n} seconds.",
                    n = secondi
                ))
            } else if output.status.success() {
                Ok(output)
            } else {
                Err(descrivi_uscita(output.status, "date"))
            }
        })
        .map_err(|errore| {
            anyhow::anyhow!(testo!(
                "Impossibile leggere la data: {errore}",
                "Cannot read the date: {errore}",
                errore = errore
            ))
        })?;
    let risposta = String::from_utf8_lossy(&output.stdout);
    let valore = risposta.trim();
    let valida = |parte: &[u8]| parte.iter().all(u8::is_ascii_digit);
    let byte = valore.as_bytes();
    if byte.len() != 15 || byte[8] != b'-' || !valida(&byte[..8]) || !valida(&byte[9..]) {
        bail!(testo!(
            "Risposta di date non valida: «{valore}».",
            r#"Invalid date response: "{valore}"."#,
            valore = valore
        ));
    }
    Ok(valore.to_owned())
}

fn segreti(tempo_massimo: Duration) -> (Segreti, bool) {
    let leggi = |file| {
        let byte = fs::read(percorso(file)).unwrap_or_default();
        String::from_utf8_lossy(&byte).into_owned()
    };
    let mut utenti = analizza_passwd(&leggi("/etc/passwd"));
    utenti.extend(
        ["USER", "LOGNAME", "SUDO_USER"]
            .into_iter()
            .filter_map(|nome| env::var(nome).ok())
            .map(|utente| utente.trim().to_owned())
            .filter(|utente| !utente.is_empty() && utente != "root"),
    );
    let mut host = Vec::new();
    for file in ["/proc/sys/kernel/hostname", "/etc/hostname"] {
        let contenuto = leggi(file);
        let intero = contenuto.lines().next().unwrap_or_default().trim();
        if !intero.is_empty() && !intero.to_ascii_lowercase().starts_with("localhost") {
            host.push(intero.to_owned());
            if let Some((breve, _)) = intero.split_once('.') {
                host.push(breve.to_owned());
            }
        }
    }
    let nmcli = sistema(
        "TUMAS_NMCLI",
        "nmcli",
        &["-t", "-e", "yes", "-f", "NAME,TYPE", "connection", "show"],
        tempo_massimo,
    )
    .ok()
    .filter(|esito| esito.interrotto.is_none())
    .map(|esito| esito.output)
    .filter(|output| output.status.success());
    let reti = nmcli.as_ref().map_or_else(Vec::new, |output| {
        analizza_nmcli(&String::from_utf8_lossy(&output.stdout))
    });
    let macchina = leggi("/etc/machine-id").trim().to_owned();
    (
        Segreti {
            utenti,
            host,
            reti,
            macchina,
        },
        nmcli.is_some(),
    )
}

fn raccogli(data: &str, tempo_massimo: Duration) -> String {
    let (segreti, nmcli) = segreti(tempo_massimo);
    let mut testo = testo!(
        "Report tecnico di Tumas OS (tumas report)\n\
         Data: {data}\n\
         Rileggi questo file prima di condividerlo.\n\
         Dati oscurati: nomi utente e nomi completi, nome del PC, nomi delle reti Wi-Fi e VPN, indirizzi IP, indirizzi MAC, indirizzi email, identificativo della macchina.\n\
         L'oscuramento è automatico e può non trovare tutto.\n",
        "Tumas OS technical report (tumas report)\n\
         Date: {data}\n\
         Read this file before sharing it.\n\
         Masked data: user names and full names, PC name, Wi-Fi and VPN network names, IP addresses, MAC addresses, email addresses, machine ID.\n\
         Masking is automatic and may not catch everything.\n",
        data = data
    );
    if !nmcli {
        testo.push_str(testo_statico!(
            "Nota: nmcli non è disponibile, i nomi delle reti non sono stati oscurati.\n",
            "Note: nmcli is not available, network names were not masked.\n"
        ));
    }
    testo.push('\n');
    let mut aggiungi = |titolo, nome, output| sezione(&mut testo, &segreti, titolo, nome, output);
    #[rustfmt::skip]
    let tumas = [
        (testo_statico!("Versione", "Version"), "tumas version", &["version"][..]),
        (testo_statico!("Stato dell'immagine", "Image status"), "tumas status", &["status"]),
        (testo_statico!("Hardware", "Hardware"), "tumas hardware", &["hardware"]),
        (testo_statico!("Codec H.264", "Codec H.264"), "tumas codec status", &["codec", "status"]),
    ];
    for (titolo, nome, argomenti) in tumas {
        let output = env::current_exe()
            .and_then(|exe| esegui_comando(Command::new(exe).args(argomenti), tempo_massimo));
        aggiungi(titolo, nome, output);
    }

    #[rustfmt::skip]
    let comandi = [
        (testo_statico!("Spazio su disco", "Disk space"),
            "df", "TUMAS_DF", &["-h", "/", "/boot", "/var"][..]),
        (testo_statico!("Servizi falliti di sistema", "System failed services"),
            "systemctl", "TUMAS_SYSTEMCTL", &["--failed", "--no-pager", "--plain"]),
        (testo_statico!("Servizi falliti dell'utente", "User failed services"),
            "systemctl", "TUMAS_SYSTEMCTL", &["--user", "--failed", "--no-pager", "--plain"]),
        (testo_statico!("Arresti anomali", "Crashes"),
            "coredumpctl", "TUMAS_COREDUMPCTL", &["list", "--no-pager", "-n", "20"]),
        (testo_statico!("Errori dell'avvio attuale", "Errors from the current boot"),
            "journalctl", "TUMAS_JOURNALCTL", &["-b", "-p", "err", "--no-pager", "--no-hostname", "-n", "300"]),
        (testo_statico!("Errori dell'avvio precedente", "Errors from the previous boot"),
            "journalctl", "TUMAS_JOURNALCTL", &["-b", "-1", "-p", "err", "--no-pager", "--no-hostname", "-n", "300"]),
    ];
    for (titolo, nome, variabile, argomenti) in comandi {
        let output = sistema(variabile, nome, argomenti, tempo_massimo);
        aggiungi(titolo, nome, output);
    }
    testo
}

fn sezione(
    testo: &mut String,
    segreti: &Segreti,
    titolo: &str,
    nome: &str,
    output: io::Result<EsitoComando>,
) {
    writeln!(testo, "=== {titolo} ===").unwrap();
    let inizio = testo.len();
    if let Ok(esito) = &output
        && let Some(secondi) = esito.interrotto
    {
        testo.push_str(&testo!(
            "Comando interrotto dopo {n} secondi: {nome} non ha risposto.\n",
            "Command stopped after {n} seconds: {nome} did not respond.\n",
            n = secondi,
            nome = nome
        ));
    }
    let inizio_flussi = testo.len();
    let mut aggiungi = |parte: &str| testo.push_str(&oscura(parte, segreti));
    match output {
        Ok(esito) => {
            let output = esito.output;
            if esito.interrotto.is_none()
                && !(output.status.success()
                    || nome == "coredumpctl" && output.status.code() == Some(1))
            {
                let errore = testo!(
                    "Comando non riuscito: {motivo}\n",
                    "Command failed: {motivo}\n",
                    motivo = descrivi_uscita(output.status, nome)
                );
                aggiungi(&errore);
            }
            aggiungi(&String::from_utf8_lossy(&output.stdout));
            aggiungi(&String::from_utf8_lossy(&output.stderr));
            if !output.stdout.is_empty()
                && !output.stdout.ends_with(b"\n")
                && !output.stderr.is_empty()
            {
                // I due flussi possono ricomporre un indirizzo sulla stessa riga.
                let sezione = oscura(&testo[inizio_flussi..], segreti);
                testo.truncate(inizio_flussi);
                testo.push_str(&sezione);
            }
        }
        Err(errore) => {
            let errore = testo!(
                "Comando non disponibile: {nome} ({errore})",
                "Command not available: {nome} ({errore})",
                nome = nome,
                errore = errore
            );
            aggiungi(&errore);
        }
    }
    if !testo[inizio..].ends_with('\n') {
        testo.push('\n');
    }
    testo.push('\n');
}
