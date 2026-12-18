#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
    process::{self, Command},
    time::{Duration, Instant},
};

const PREDEFINITO: &str = "home/tumas-report-20261217-143005.txt";
#[rustfmt::skip]
const PROGRAMMI: [(&str, &str, &str); 11] = [
    ("date", "TUMAS_DATE", "20261217-143005\n"),
    ("df", "TUMAS_DF", "dischi"),
    ("systemctl", "TUMAS_SYSTEMCTL", "servizi\n"),
    ("coredumpctl", "TUMAS_COREDUMPCTL", "crash\n"),
    ("journalctl", "TUMAS_JOURNALCTL", "journal\n"),
    ("nmcli", "TUMAS_NMCLI", "Casa\\:Fibra:802-11-wireless\nAzienda:vpn\nCablata:802-3-ethernet\n"),
    ("rpm-ostree", "TUMAS_RPM_OSTREE", ""),
    ("lspci", "TUMAS_LSPCI", ""),
    ("mokutil", "TUMAS_MOKUTIL", "SecureBoot enabled\n"),
    ("systemd-detect-virt", "TUMAS_SYSTEMD_DETECT_VIRT", "none\n"),
    ("tumas-openh264", "TUMAS_OPENH264", "stato=attivo\nversione=2.6.0\n"),
];

const SCRIPT: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    for argomento do printf '%s\n' "$argomento"; done
} >> "$0.argomenti"
printf '%s\n' "$LC_ALL" >> "$0.locale"
cat "$0.stdout"
if [ -f "$0.stderr" ]; then cat "$0.stderr" >&2; fi
IFS= read -r codice < "$0.codice"
exit "$codice"
"#;

#[rustfmt::skip]
const TITOLI: [(&str, &str, &str); 10] = [
    ("Versione", "Version", "Tumas OS di prova"),
    ("Stato dell'immagine", "Image status", "tumas-fixture"),
    ("Hardware", "Hardware", "Processore di prova"),
    ("Codec H.264", "Codec H.264", "2.6.0"),
    ("Spazio su disco", "Disk space", "dischi"),
    ("Servizi falliti di sistema", "System failed services", "servizi"),
    ("Servizi falliti dell'utente", "User failed services", "servizi"),
    ("Arresti anomali", "Crashes", "crash"),
    ("Errori dell'avvio attuale", "Errors from the current boot", "journal"),
    ("Errori dell'avvio precedente", "Errors from the previous boot", "journal"),
];

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-report-{}-{nome}", process::id()));
        fs::create_dir(&cartella).unwrap();
        let prova = Self(cartella);
        for directory in ["home", "lavoro", "radice"] {
            fs::create_dir(prova.0.join(directory)).unwrap();
        }
        prova.scrivi(
            "radice/etc/os-release",
            "PRETTY_NAME=\"Tumas OS di prova\"\nIMAGE_VERSION=0.5.5.20261217\n",
        );
        prova.scrivi(
            "radice/proc/cpuinfo",
            "processor: 0\nmodel name: Processore di prova\n",
        );
        for (programma, _, stdout) in PROGRAMMI {
            prova.scrivi(programma, SCRIPT);
            fs::set_permissions(prova.0.join(programma), fs::Permissions::from_mode(0o700))
                .unwrap();
            prova.risposta(programma, stdout, 0);
        }
        prova.immagine("tumas-fixture");
        prova
    }

    fn scrivi(&self, file: &str, contenuto: impl AsRef<[u8]>) {
        let file = self.0.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contenuto).unwrap();
    }

    fn risposta(&self, nome: &str, stdout: &str, codice: u8) {
        self.scrivi(&format!("{nome}.stdout"), stdout);
        self.scrivi(&format!("{nome}.codice"), format!("{codice}\n"));
    }

    fn immagine(&self, immagine: &str) {
        let json = format!(
            r#"{{"deployments":[{{"booted":true,"checksum":"abc123","osname":"tumas","container-image-reference":"{immagine}"}}]}}"#
        );
        self.risposta("rpm-ostree", &json, 0);
    }

    fn tumas(&self, lingua: &str, argomenti: &[&str]) -> Command {
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", format!("{lingua}.UTF-8"))
            .env("HOME", self.0.join("home"))
            .env("TUMAS_RADICE", self.0.join("radice"))
            .env("TUMAS_OS_RELEASE", self.0.join("radice/etc/os-release"))
            .current_dir(self.0.join("lavoro"))
            .arg("report")
            .args(argomenti);
        for (programma, variabile, _) in PROGRAMMI {
            comando.env(variabile, self.0.join(programma));
        }
        comando
    }

    fn leggi(&self, nome: &str) -> String {
        fs::read_to_string(self.0.join(nome)).unwrap()
    }

    fn report(&self, nome: &str) -> String {
        let permessi = fs::metadata(self.0.join(nome)).unwrap().permissions();
        assert_eq!(permessi.mode() & 0o777, 0o600);
        self.leggi(nome)
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn successo(comando: &mut Command) -> String {
    let output = comando.output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn errore(comando: &mut Command, messaggio: &str) {
    let output = comando.output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains(messaggio), "{stderr}");
}

fn sezioni(testo: &str, inglese: bool) {
    let (testata, sezioni) = testo.split_once("\n\n").unwrap();
    let attesa = if inglese {
        "Tumas OS technical report (tumas report)\nDate: 20261217-143005\nRead this file before sharing it.\nMasked data: user names and full names, PC name, Wi-Fi and VPN network names, IP addresses, MAC addresses, email addresses, machine ID.\nMasking is automatic and may not catch everything."
    } else {
        "Report tecnico di Tumas OS (tumas report)\nData: 20261217-143005\nRileggi questo file prima di condividerlo.\nDati oscurati: nomi utente e nomi completi, nome del PC, nomi delle reti Wi-Fi e VPN, indirizzi IP, indirizzi MAC, indirizzi email, identificativo della macchina.\nL'oscuramento è automatico e può non trovare tutto."
    };
    assert_eq!(testata, attesa);
    let sezioni: Vec<_> = sezioni.split_inclusive("\n\n").collect();
    assert_eq!(sezioni.len(), TITOLI.len(), "{testo}");
    for (sezione, (it, en, contenuto)) in sezioni.into_iter().zip(TITOLI) {
        let titolo = format!("=== {} ===\n", if inglese { en } else { it });
        assert!(sezione.starts_with(&titolo), "{sezione}");
        assert!(sezione.contains(contenuto), "{sezione}");
        assert!(sezione.ends_with("\n\n"), "{sezione}");
    }
}

#[test]
fn scrive_in_home_e_raccoglie_le_sezioni_in_ordine() {
    let prova = Prova::nuova("home");
    let stdout = successo(&mut prova.tumas("it", &[]));
    assert_eq!(
        stdout,
        format!(
            "Report scritto in: {}\nNon è stato inviato nulla.\nRileggilo prima di condividerlo.\n",
            prova.0.join(PREDEFINITO).display()
        )
    );
    let testo = prova.report(PREDEFINITO);
    sezioni(&testo, false);
    assert!(testo.contains("Nome: Tumas OS di prova"));
}

#[test]
fn scrive_nel_percorso_relativo_indicato_in_inglese() {
    let prova = Prova::nuova("output");
    let stdout = successo(
        prova
            .tumas("en", &["--output", "assistenza.txt"])
            .env_remove("HOME"),
    );
    assert_eq!(
        stdout,
        "Report written to: assistenza.txt\nNothing was sent.\nRead it before sharing it.\n"
    );
    let testo = prova.report("lavoro/assistenza.txt");
    sezioni(&testo, true);
    assert!(testo.contains("Name: Tumas OS di prova"));
    assert!(!prova.0.join(PREDEFINITO).exists());
}

#[test]
fn rifiuta_file_e_collegamenti_anche_pendenti() {
    let prova = Prova::nuova("esiste");
    prova.scrivi("lavoro/esistente", "originale\n");
    let rifiuta = |file| {
        errore(
            &mut prova.tumas("it", &["--output", file]),
            &format!("Il file «{file}» esiste già. Usa --output per scegliere un altro nome."),
        );
    };
    rifiuta("esistente");
    for (link, destinazione) in [("link", "esistente"), ("pendente", "mancante")] {
        let percorso = prova.0.join("lavoro").join(link);
        symlink(destinazione, &percorso).unwrap();
        rifiuta(link);
        assert_eq!(
            fs::read_link(percorso).unwrap(),
            PathBuf::from(destinazione)
        );
    }
    assert_eq!(prova.leggi("lavoro/esistente"), "originale\n");
    assert!(!prova.0.join("lavoro/mancante").exists());
}

#[test]
fn conserva_output_ed_errori_e_prosegue() {
    let prova = Prova::nuova("comandi");
    prova.risposta("systemctl", "servizi\n", 3);
    prova.scrivi("systemctl.stderr", b"accesso negato \xff\n");
    prova.risposta("coredumpctl", "nessun arresto", 1);
    successo(
        prova
            .tumas("it", &[])
            .env("TUMAS_JOURNALCTL", prova.0.join("inesistente")),
    );
    let testo = prova.report(PREDEFINITO);
    assert!(testo.contains("=== Spazio su disco ===\ndischi\n\n"));
    assert!(testo.contains(
        "Comando non riuscito: systemctl è uscito con codice 3.\nservizi\naccesso negato �\n"
    ));
    assert!(testo.contains("=== Arresti anomali ===\nnessun arresto\n\n"));
    assert_eq!(
        testo
            .matches("Comando non disponibile: journalctl (")
            .count(),
        2
    );
}

#[test]
fn oscura_i_dati_in_tutte_le_sezioni_anche_su_stderr() {
    let prova = Prova::nuova("privacy");
    let sensibili = "mario Mario Rossi pc-di-mario Casa:Fibra Azienda 192.0.2.10 2001:db8::1 00:11:22:33:44:55 nome@esempio.test accesso:segreto@host 847fa35b4150414eafc7c388c8e9caef";
    let pubblici = "user@1000.service 0.5.5.20261217 08:45:43 0000:01:00.0 127.0.0.1 ::1 Cablata";
    prova.scrivi(
        "radice/etc/passwd",
        "mario:x:1000:1000:Mario Rossi,ufficio:/home/mario:/bin/sh\n",
    );
    prova.scrivi("radice/etc/hostname", "pc-di-mario.example\n");
    prova.scrivi("radice/proc/sys/kernel/hostname", "altro.example\n");
    prova.scrivi(
        "radice/etc/machine-id",
        "847fa35b4150414eafc7c388c8e9caef\n",
    );
    prova.scrivi(
        "radice/etc/os-release",
        format!("PRETTY_NAME=\"{sensibili}\"\nVERSION_ID=1\n"),
    );
    prova.immagine(sensibili);
    prova.scrivi(
        "radice/proc/cpuinfo",
        format!("processor: 0\nmodel name: {sensibili}\n"),
    );
    prova.risposta(
        "tumas-openh264",
        &format!("stato=attivo\nversione={sensibili}\n"),
        0,
    );
    for programma in ["df", "systemctl", "coredumpctl"] {
        prova.risposta(
            programma,
            &format!("{sensibili} {pubblici}\npeer 192.0."),
            0,
        );
        prova.scrivi(&format!("{programma}.stderr"), "2.23: errore\n");
    }
    let journal = "connect to 192.0.2.11: Connection refused\n\
                   peer 192.0.2.12:abc chiuso\n\
                   server 192.0.2.13:53: timeout\n\
                   intervallo 192.0.2.14-192.0.2.15 fine\n\
                   host 2001:db8::17: unreachable\n\
                   disconnesso da 02:aa:bb:cc:dd:18: motivo 3\n\
                   /org/bluez/hci0/dev_02_AA_BB_CC_DD_19\n\
                   MAC=02:aa:bb:cc:dd:21:02:aa:bb:cc:dd:22:08:00";
    prova.risposta(
        "journalctl",
        &format!("{journal}\n{sensibili} {pubblici}"),
        0,
    );
    prova.scrivi(
        "journalctl.stderr",
        "Mario Rossi pc-di-mario.example altro.example altro utente-di-prova\n",
    );
    successo(prova.tumas("it", &[]).env("SUDO_USER", "utente-di-prova"));
    let testo = prova.report(PREDEFINITO);
    for valore in sensibili.split_whitespace().chain([
        "accesso",
        "segreto",
        "altro",
        "utente-di-prova",
        "192.0.2.11",
        "192.0.2.12",
        "192.0.2.13",
        "192.0.2.14",
        "192.0.2.15",
        "192.0.2.23",
        "2001:db8::17",
        "02:aa:bb:cc:dd:18",
        "02_AA_BB_CC_DD_19",
        "02:aa:bb:cc:dd:21",
        "02:aa:bb:cc:dd:22",
    ]) {
        assert!(!testo.contains(valore), "{valore}: {testo}");
    }
    let segnaposti = "<user> <host> <network> <ip> <mac> <email> <machine-id>";
    assert_eq!(testo.matches("peer <ip>: errore\n").count(), 4);
    let sezioni: Vec<_> = testo.split("\n=== ").skip(1).collect();
    assert_eq!(sezioni.len(), TITOLI.len());
    for sezione in sezioni {
        for valore in segnaposti.split_ascii_whitespace() {
            assert!(sezione.contains(valore), "{valore}: {sezione}");
        }
    }
    assert!(
        testo.contains(&format!("{pubblici}<user> <host>")),
        "{testo}"
    );
    let atteso = "connect to <ip>: Connection refused\n\
                  peer <ip>:abc chiuso\n\
                  server <ip>:53: timeout\n\
                  intervallo <ip>-<ip> fine\n\
                  host <ip>: unreachable\n\
                  disconnesso da <mac>: motivo 3\n\
                  /org/bluez/hci0/dev_<mac>\n\
                  MAC=<mac>\n";
    for (titolo, _, _) in &TITOLI[8..] {
        assert!(
            testo.contains(&format!("=== {titolo} ===\n{atteso}")),
            "{testo}"
        );
    }
}

#[test]
fn segnala_nmcli_mancante_o_fallito_nella_testata() {
    let prova = Prova::nuova("senza-nmcli");
    successo(
        prova
            .tumas("it", &[])
            .env("TUMAS_NMCLI", prova.0.join("inesistente")),
    );
    assert!(
        prova.report(PREDEFINITO).contains(
            "Nota: nmcli non è disponibile, i nomi delle reti non sono stati oscurati.\n\n"
        )
    );
    prova.risposta("nmcli", "Casa\\:Fibra:vpn\n", 3);
    successo(&mut prova.tumas("en", &["--output", "en.txt"]));
    assert!(
        prova
            .report("lavoro/en.txt")
            .contains("Note: nmcli is not available, network names were not masked.\n\n")
    );
}

#[test]
fn invoca_i_comandi_con_argomenti_e_locale_previsti() {
    let prova = Prova::nuova("argomenti");
    successo(&mut prova.tumas("it", &[]));
    #[rustfmt::skip]
    let argomenti_attesi = [
        ("date", "---\n+%Y%m%d-%H%M%S\n"),
        ("df", "---\n-h\n/\n/boot\n/var\n"),
        ("systemctl", "---\n--failed\n--no-pager\n--plain\n---\n--user\n--failed\n--no-pager\n--plain\n"),
        ("coredumpctl", "---\nlist\n--no-pager\n-n\n20\n"),
        ("journalctl", concat!(
            "---\n-b\n-p\nerr\n--no-pager\n--no-hostname\n-n\n300\n",
            "---\n-b\n-1\n-p\nerr\n--no-pager\n--no-hostname\n-n\n300\n",
        )),
        ("nmcli", "---\n-t\n-e\nyes\n-f\nNAME,TYPE\nconnection\nshow\n"),
    ];
    for (nome, argomenti) in argomenti_attesi {
        assert_eq!(prova.leggi(&format!("{nome}.argomenti")), argomenti);
        assert_eq!(
            prova.leggi(&format!("{nome}.locale")),
            "C.UTF-8\n".repeat(argomenti.matches("---").count())
        );
    }
}

#[test]
fn aiuto_in_italiano_e_in_inglese() {
    let prova = Prova::nuova("aiuto");
    #[rustfmt::skip]
    let casi = [
        ("it", "Uso", "Crea un file di testo con i dati tecnici per l'assistenza", "File in cui scrivere il report"),
        ("en", "Usage", "Create a text file with technical data for support", "File to write the report to"),
    ];
    for (lingua, uso, descrizione, opzione) in casi {
        let testo = successo(&mut prova.tumas(lingua, &["-h"]));
        assert!(testo.starts_with(descrizione), "{testo}");
        assert!(
            testo.contains(&format!("{uso}: tumas report [--output FILE]")),
            "{testo}"
        );
        assert!(
            testo
                .lines()
                .any(|riga| riga.contains("--output <FILE>") && riga.ends_with(opzione)),
            "{testo}"
        );
    }
}

#[test]
fn data_non_valida_o_mancante_e_home_vuota() {
    let prova = Prova::nuova("data");
    for valore in [
        "20261217-14300",
        "20261217_143005",
        "20261217-14300a",
        "2026 1217-143005",
    ] {
        prova.risposta("date", valore, 0);
        errore(
            &mut prova.tumas("it", &["--output", "assistenza.txt"]),
            &format!("Risposta di date non valida: «{valore}»."),
        );
    }
    errore(
        prova
            .tumas("en", &[])
            .env("TUMAS_DATE", prova.0.join("inesistente")),
        "Cannot read the date:",
    );
    prova.risposta("date", "20261217-143005", 0);
    errore(prova.tumas("it", &[]).env("HOME", ""), "HOME non impostata");
    for cartella in ["home", "lavoro"] {
        assert_eq!(fs::read_dir(prova.0.join(cartella)).unwrap().count(), 0);
    }
}

#[test]
fn interrompe_journalctl_e_scrive_tutte_le_sezioni() {
    let prova = Prova::nuova("journalctl-bloccato");
    prova.scrivi("journalctl", "#!/bin/sh\nexec sleep 30\n");
    let inizio = Instant::now();
    successo(prova.tumas("it", &[]).env("TUMAS_REPORT_TEMPO_MAX", "1"));
    assert!(inizio.elapsed() < Duration::from_secs(15));

    let testo = prova.report(PREDEFINITO);
    assert_eq!(testo.matches("\n=== ").count(), TITOLI.len());
    for (titolo, _, _) in &TITOLI[8..] {
        let atteso = format!(
            "=== {titolo} ===\nComando interrotto dopo 1 secondi: journalctl non ha risposto.\n\n"
        );
        assert!(testo.contains(&atteso), "{testo}");
    }
}

#[test]
fn conserva_l_output_parziale_con_le_pipe_aperte() {
    let prova = Prova::nuova("pipe-aperte");
    prova.scrivi(
        "df",
        "#!/bin/sh\necho parziale\nprintf 'peer 192.0.'\necho '2.23: errore' >&2\nsleep 30 &\nwait\n",
    );
    let inizio = Instant::now();
    successo(prova.tumas("it", &[]).env("TUMAS_REPORT_TEMPO_MAX", "1"));
    assert!(inizio.elapsed() < Duration::from_secs(15));

    let testo = prova.report(PREDEFINITO);
    assert_eq!(testo.matches("\n=== ").count(), TITOLI.len());
    assert!(testo.contains(
        "=== Spazio su disco ===\nComando interrotto dopo 1 secondi: df non ha risposto.\nparziale\npeer <ip>: errore\n\n=== Servizi falliti di sistema ===\n"
    ));
}

#[test]
fn segnala_in_inglese_un_comando_interrotto() {
    let prova = Prova::nuova("tempo-inglese");
    prova.scrivi("df", "#!/bin/sh\nexec sleep 30\n");
    successo(prova.tumas("en", &[]).env("TUMAS_REPORT_TEMPO_MAX", "1"));

    let testo = prova.report(PREDEFINITO);
    assert_eq!(testo.matches("\n=== ").count(), TITOLI.len());
    assert!(testo.contains(
        "=== Disk space ===\nCommand stopped after 1 seconds: df did not respond.\n\n=== System failed services ===\n"
    ));
}

#[test]
fn ignora_un_tempo_massimo_non_valido() {
    let prova = Prova::nuova("tempo-non-valido");
    for valore in ["abc", "0", "", "-1"] {
        let argomenti = ["--output", &format!("report-{valore}.txt")];
        successo(
            prova
                .tumas("it", &argomenti)
                .env("TUMAS_REPORT_TEMPO_MAX", valore),
        );
        let testo = prova.report(&format!("lavoro/{}", argomenti[1]));
        sezioni(&testo, false);
        assert!(!testo.contains("Comando interrotto"), "{testo}");
    }
}
