use std::{
    env,
    fmt::Write as _,
    fs::{self, File, OpenOptions, Permissions},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    process::{Command, ExitCode, Output, Stdio},
};

use anyhow::{Context, Result, bail};

use crate::{
    compat::{comando_sostituibile, descrivi_uscita, percorso},
    lingua::{testo, testo_statico},
    oscura::{Segreti, analizza_nmcli, analizza_passwd, oscura},
};

pub(crate) fn esegui(output: Option<&Path>) -> Result<ExitCode> {
    let data = data()?;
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

    if let Err(errore) = scrivi(aperto, &data) {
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

fn scrivi(mut file: File, data: &str) -> io::Result<()> {
    file.set_permissions(Permissions::from_mode(0o600))?;
    file.write_all(raccogli(data).as_bytes())?;
    file.sync_all()
}

fn sistema(variabile: &str, nome: &str, argomenti: &[&str]) -> io::Result<Output> {
    comando_sostituibile(variabile, nome)
        .args(argomenti)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .output()
}

fn data() -> Result<String> {
    let output = sistema("TUMAS_DATE", "date", &["+%Y%m%d-%H%M%S"])
        .map_err(|errore| errore.to_string())
        .and_then(|output| {
            if output.status.success() {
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

fn segreti() -> (Segreti, bool) {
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
    )
    .ok()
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

fn raccogli(data: &str) -> String {
    let (segreti, nmcli) = segreti();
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
        let output = env::current_exe().and_then(|exe| {
            Command::new(exe)
                .args(argomenti)
                .stdin(Stdio::null())
                .output()
        });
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
        aggiungi(titolo, nome, sistema(variabile, nome, argomenti));
    }
    testo
}

fn sezione(
    testo: &mut String,
    segreti: &Segreti,
    titolo: &str,
    nome: &str,
    output: io::Result<Output>,
) {
    writeln!(testo, "=== {titolo} ===").unwrap();
    let inizio = testo.len();
    let mut aggiungi = |parte: &str| testo.push_str(&oscura(parte, segreti));
    match output {
        Ok(output) => {
            if !(output.status.success()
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
                let sezione = oscura(&testo[inizio..], segreti);
                testo.truncate(inizio);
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
