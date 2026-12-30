use std::{path::Path, process::Command};

fn tumas() -> Command {
    let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
    comando.env("TUMAS_LINGUA", "it");
    comando
}

fn tumas_inglese() -> Command {
    let mut comando = tumas();
    comando.env("TUMAS_LINGUA", "en");
    comando
}

fn versione(mut comando: Command, file: &str) -> std::process::Output {
    let percorso = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/dati")
        .join(file);
    comando
        .arg("version")
        .env("TUMAS_OS_RELEASE", percorso)
        .output()
        .unwrap()
}

#[test]
fn mostra_nome_e_versione() {
    for (file, nome, versione_attesa) in [
        ("tumas", "Tumas OS 0.2.3 Alpha", "0.2.3.20261209"),
        ("senza-virgolette", "Tumas OS", "45"),
        ("virgolette-singole", "Tumas OS", "0.2.3.20261209"),
    ] {
        let output = versione(tumas(), file);
        assert!(output.status.success(), "{file}: {:?}", output.stderr);
        let atteso = format!("Nome: {nome}\nVersione: {versione_attesa}\n");
        assert_eq!(output.stdout, atteso.as_bytes());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn mostra_la_versione_del_pacchetto() {
    let atteso = format!("tumas {}\n", env!("CARGO_PKG_VERSION"));
    let percorso_inesistente = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dati/inesistente");
    for opzione in ["--version", "-V"] {
        let output = tumas()
            .arg(opzione)
            .env("TUMAS_OS_RELEASE", &percorso_inesistente)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{opzione}: {output:?}");
        assert_eq!(output.stdout, atteso.as_bytes(), "{opzione}");
        assert!(output.stderr.is_empty(), "{opzione}: {output:?}");
    }
}

#[test]
fn segnala_file_o_campi_mancanti() {
    for (file, messaggio) in [
        ("senza-nome", "Chiave PRETTY_NAME mancante"),
        (
            "senza-versione",
            "Chiave IMAGE_VERSION o VERSION_ID mancante",
        ),
        ("inesistente", "Impossibile leggere il file"),
    ] {
        let output = versione(tumas(), file);
        assert!(!output.status.success(), "{file}");
        assert!(output.stdout.is_empty());
        let errore = String::from_utf8(output.stderr).unwrap();
        assert!(errore.contains(messaggio), "{file}: {errore}");
    }
}

#[test]
fn mostra_lo_stesso_aiuto_in_italiano() {
    let esplicito = tumas().arg("--help").output().unwrap();
    let implicito = tumas().output().unwrap();
    assert!(esplicito.status.success() && implicito.status.success());
    assert!(esplicito.stderr.is_empty() && implicito.stderr.is_empty());
    assert_eq!(esplicito.stdout, implicito.stdout);
    let aiuto = String::from_utf8(esplicito.stdout).unwrap();
    assert!(aiuto.contains("Uso: tumas [COMMAND]"));
    assert!(aiuto.contains("Comandi:\n  version"));
    let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
    for (opzione, descrizione) in [
        ("-h, --help", "Mostra questo aiuto"),
        ("-V, --version", "Mostra la versione di tumas"),
    ] {
        assert!(
            opzioni.lines().any(|riga| {
                riga.trim_start()
                    .strip_prefix(opzione)
                    .is_some_and(|testo| testo.trim_start() == descrizione)
            }),
            "{aiuto}"
        );
    }
    for comando in [
        "update", "rollback", "theme", "install", "remove", "list", "search", "compat", "migrate",
        "hardware", "codec", "libs", "report",
    ] {
        assert!(
            aiuto
                .lines()
                .any(|riga| riga.split_whitespace().next() == Some(comando))
        );
    }
}

#[test]
fn mostra_aiuto_di_libs_in_italiano() {
    for (uso, descrizione) in [
        (
            "libs [COMMAND]",
            "Gestisce le librerie aggiuntive di Tumas OS",
        ),
        (
            "libs list [--json]",
            "Elenca i gruppi di librerie disponibili",
        ),
        (
            "libs install GROUP...",
            "Installa uno o più gruppi di librerie",
        ),
        (
            "libs remove GROUP...",
            "Rimuove uno o più gruppi di librerie",
        ),
    ] {
        let comandi = uso
            .split_whitespace()
            .take_while(|parola| parola.bytes().all(|byte| byte.is_ascii_lowercase()));
        let output = tumas().args(comandi).arg("--help").output().unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        let aiuto = String::from_utf8(output.stdout).unwrap();
        assert!(aiuto.starts_with(descrizione), "{aiuto}");
        assert!(
            aiuto
                .lines()
                .any(|riga| riga == format!("Uso: tumas {uso}")),
            "{aiuto}"
        );
        assert_eq!(
            aiuto.contains("Comandi:\n"),
            uso.ends_with("[COMMAND]"),
            "{aiuto}"
        );
    }
}

#[test]
fn mostra_aiuto_di_hardware() {
    let output = tumas().args(["hardware", "-h"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    assert!(
        aiuto
            .lines()
            .any(|riga| riga == "Uso: tumas hardware [--json]")
    );
    assert!(aiuto.contains("Mostra un riepilogo del PC per la diagnosi"));
    let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
    assert!(opzioni.lines().any(|riga| {
        riga.trim_start().starts_with("--json")
            && riga.contains("Stampa il riepilogo in formato JSON")
    }));
}

#[test]
fn mostra_aiuto_dei_comandi_compat() {
    for (argomenti, uso, descrizione) in [
        (
            &["compat", "-h"][..],
            "Uso: tumas compat <COMMAND>",
            "Esegue programmi Windows e mostra il supporto disponibile",
        ),
        (
            &["compat", "run", "-h"][..],
            "Uso: tumas compat run FILE [ARGUMENTS...]",
            "Esegue un programma Windows con Bottles o Wine",
        ),
        (
            &["compat", "status", "-h"][..],
            "Uso: tumas compat status [--json]",
            "Mostra lo stato del supporto per i programmi Windows",
        ),
        (
            &["compat", "list", "-h"][..],
            "Uso: tumas compat list [TEXT] [--json]",
            "Elenca i programmi Windows e il loro supporto",
        ),
        (
            &["compat", "dualboot", "-h"][..],
            "Uso: tumas compat dualboot [--json]",
            "Mostra gli indizi del dual boot con Windows",
        ),
        (
            &["compat", "vm", "-h"][..],
            "Uso: tumas compat vm [--json]",
            "Mostra i controlli per Windows in macchina virtuale",
        ),
        (
            &["compat", "add", "-h"][..],
            "Uso: tumas compat add [COMPONENT...] [--accept-license] [--json]",
            "Installa i componenti di Microsoft per i programmi Windows",
        ),
    ] {
        let output = tumas().args(argomenti).output().unwrap();
        assert!(output.status.success(), "{argomenti:?}: {output:?}");
        assert!(output.stderr.is_empty(), "{argomenti:?}: {output:?}");
        let aiuto = String::from_utf8(output.stdout).unwrap();
        assert!(aiuto.lines().any(|riga| riga == uso), "{aiuto}");
        assert!(aiuto.contains(descrizione), "{aiuto}");
        if argomenti == ["compat", "-h"] {
            let (_, comandi) = aiuto.split_once("Comandi:\n").unwrap();
            for comando in ["run", "status", "list", "dualboot", "vm", "add"] {
                assert!(
                    comandi
                        .lines()
                        .any(|riga| { riga.split_whitespace().next() == Some(comando) })
                );
            }
        }
        if argomenti == ["compat", "status", "-h"] {
            let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
            assert!(opzioni.lines().any(|riga| {
                riga.trim_start().starts_with("--json")
                    && riga.contains("Stampa lo stato in formato JSON")
            }));
        }
        if argomenti == ["compat", "list", "-h"] || argomenti == ["compat", "add", "-h"] {
            let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
            assert!(opzioni.lines().any(|riga| {
                riga.trim_start().starts_with("--json")
                    && riga.contains("Stampa l'elenco in formato JSON")
            }));
        }
        if argomenti == ["compat", "dualboot", "-h"] || argomenti == ["compat", "vm", "-h"] {
            let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
            assert!(opzioni.lines().any(|riga| {
                riga.trim_start().starts_with("--json")
                    && riga.contains("Stampa il riepilogo in formato JSON")
            }));
        }
        if argomenti == ["compat", "add", "-h"] {
            let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
            assert!(opzioni.lines().any(|riga| {
                riga.trim_start().starts_with("--accept-license")
                    && riga.contains("Accetta le licenze senza chiedere conferma")
            }));
        }
    }
}

#[test]
fn mostra_aiuto_dei_comandi_migra() {
    let output = tumas().args(["migrate", "-h"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    let uso = "Uso: tumas migrate <COMMAND>";
    assert!(aiuto.lines().any(|riga| riga == uso));
    assert!(aiuto.contains("Copia i file da Windows a Tumas OS"));
    assert!(aiuto.contains("Comandi:\n  find"));
    assert!(
        aiuto
            .lines()
            .any(|riga| riga.trim_start().starts_with("copy "))
    );

    let output = tumas().args(["migrate", "find", "-h"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    let uso = "Uso: tumas migrate find [--json]";
    assert!(aiuto.lines().any(|riga| riga == uso));
    assert!(aiuto.contains("Elenca i profili utente di Windows"));
    let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
    assert!(
        opzioni
            .lines()
            .any(|riga| riga.trim_start().starts_with("--json"))
    );
    assert!(aiuto.contains("Stampa l'elenco in formato JSON"));

    let argomenti = &["migrate", "copy", "-h"];
    let output = tumas().args(argomenti).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    let uso =
        "Uso: tumas migrate copy --from PROFILE [--onedrive] [--folders LIST] [--dry-run] [--json]";
    assert!(aiuto.lines().any(|riga| riga == uso));
    assert!(aiuto.contains("Copia i file del profilo Windows nelle cartelle utente"));
    let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
    for (opzione, descrizione) in [
        (
            "--from",
            "Cartella del profilo utente di Windows da copiare",
        ),
        (
            "--folders",
            "Cartelle da copiare, separate da virgole: desktop, documents, pictures, music, videos, downloads",
        ),
        (
            "--dry-run",
            "Mostra cosa verrebbe copiato senza scrivere nulla",
        ),
        ("--json", "Stampa il riepilogo in formato JSON"),
    ] {
        assert!(
            opzioni
                .lines()
                .any(|riga| riga.trim_start().starts_with(opzione))
        );
        assert!(aiuto.contains(descrizione));
    }
}

#[test]
fn mostra_aiuto_dei_comandi_flatpak() {
    for (comando, uso, descrizione) in [
        (
            "install",
            "Uso: tumas install ID [--yes]",
            "Installa un'applicazione da Flathub",
        ),
        (
            "remove",
            "Uso: tumas remove ID [--yes]",
            "Rimuove un'applicazione installata",
        ),
        (
            "list",
            "Uso: tumas list",
            "Elenca le applicazioni installate",
        ),
        (
            "search",
            "Uso: tumas search TEXT",
            "Cerca applicazioni su Flathub",
        ),
    ] {
        let output = tumas().args([comando, "-h"]).output().unwrap();
        assert!(output.status.success(), "{comando}: {output:?}");
        assert!(output.stderr.is_empty(), "{comando}: {output:?}");
        let aiuto = String::from_utf8(output.stdout).unwrap();
        assert!(aiuto.lines().any(|riga| riga == uso), "{aiuto}");
        assert!(aiuto.contains(descrizione), "{aiuto}");
        if matches!(comando, "install" | "remove") {
            let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
            assert!(opzioni.lines().any(|riga| {
                riga.trim_start().starts_with("--yes")
                    && riga.contains("Non chiede conferma a flatpak")
            }));
        }
    }
}

#[test]
fn mostra_aiuto_del_tema_e_uso_di_avvio() {
    let output = tumas().args(["theme", "--help"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    for comando in ["list", "set", "boot"] {
        assert!(
            aiuto
                .lines()
                .any(|riga| riga.split_whitespace().next() == Some(comando))
        );
    }

    let output = tumas().args(["theme", "boot", "--help"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    assert!(aiuto.contains("Uso: tumas theme boot PALETTE {light,dark}"));
}

#[test]
fn avvio_rifiuta_auto_su_stderr() {
    let output = tumas()
        .args(["theme", "boot", "tumas-it", "auto"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Variante sconosciuta: auto\nUso: tumas theme boot PALETTE {light,dark}\n"
    );
}

#[test]
fn mostra_lo_stesso_aiuto_in_inglese() {
    let esplicito = tumas_inglese().arg("--help").output().unwrap();
    let implicito = tumas_inglese().output().unwrap();
    assert!(esplicito.status.success() && implicito.status.success());
    assert!(esplicito.stderr.is_empty() && implicito.stderr.is_empty());
    assert_eq!(esplicito.stdout, implicito.stdout);
    let aiuto = String::from_utf8(esplicito.stdout).unwrap();
    for testo in [
        "Tools for Tumas OS",
        "Usage: tumas [COMMAND]",
        "Commands:\n  version",
        "Options:",
        "Print this help",
        "Print tumas version",
    ] {
        assert!(aiuto.contains(testo), "{aiuto}");
    }
}

#[test]
fn mostra_aiuto_inglese_di_ogni_comando() {
    let casi: &[(&str, &str, &[&str])] = &[
        ("version", "Show the system name and version", &[]),
        (
            "status [--json]",
            "Show the system image status",
            &["Print the summary as JSON"],
        ),
        (
            "update",
            "Prepare the system update for the next reboot",
            &[],
        ),
        (
            "rollback",
            "Prepare the rollback to the previous version for the next reboot",
            &[],
        ),
        (
            "theme <COMMAND>",
            "Manage the Plasma theme and lock screen background",
            &[],
        ),
        ("theme list", "List the available palettes", &[]),
        (
            "theme set PALETTE {light,dark,auto}",
            "Set the palette and variant",
            &[],
        ),
        (
            "theme boot PALETTE {light,dark}",
            "Set the boot theme for the next reboot",
            &[],
        ),
        (
            "install ID [--yes]",
            "Install an application from Flathub",
            &["Do not ask flatpak for confirmation"],
        ),
        (
            "remove ID [--yes]",
            "Remove an installed application",
            &["Do not ask flatpak for confirmation"],
        ),
        ("list", "List the installed applications", &[]),
        ("search TEXT", "Search applications on Flathub", &[]),
        (
            "compat <COMMAND>",
            "Run Windows programs and show the available support",
            &[],
        ),
        (
            "compat run FILE [ARGUMENTS...]",
            "Run a Windows program with Bottles or Wine",
            &[],
        ),
        (
            "compat status [--json]",
            "Show the support status for Windows programs",
            &["Print the status as JSON"],
        ),
        (
            "compat list [TEXT] [--json]",
            "List Windows programs and their support",
            &["Print the list as JSON"],
        ),
        (
            "compat dualboot [--json]",
            "Show dual boot hints with Windows",
            &["Print the summary as JSON"],
        ),
        (
            "compat vm [--json]",
            "Show the checks for Windows in a virtual machine",
            &["Print the summary as JSON"],
        ),
        (
            "compat add [COMPONENT...] [--accept-license] [--json]",
            "Install the Microsoft components for Windows programs",
            &[
                "Accept the licenses without asking",
                "Print the list as JSON",
            ],
        ),
        (
            "migrate <COMMAND>",
            "Copy files from Windows to Tumas OS",
            &[],
        ),
        (
            "migrate find [--json]",
            "List the Windows user profiles",
            &["Print the list as JSON"],
        ),
        (
            "migrate copy --from PROFILE [--onedrive] [--folders LIST] [--dry-run] [--json]",
            "Copy the Windows profile files into the user folders",
            &[
                "Windows user profile folder to copy",
                "Also copy Desktop, Documents and Pictures from OneDrive",
                "Folders to copy, separated by commas: desktop, documents, pictures, music, videos, downloads",
                "Show what would be copied without writing anything",
                "Print the summary as JSON",
            ],
        ),
        (
            "hardware [--json]",
            "Show a PC summary for diagnostics",
            &["Print the summary as JSON"],
        ),
        (
            "codec [COMMAND]",
            "Manage the system H.264 (OpenH264) codec",
            &[],
        ),
        (
            "codec status [--json]",
            "Show the H.264 codec status",
            &["Print the summary as JSON"],
        ),
        ("codec enable", "Enable the H.264 codec", &[]),
        ("codec disable", "Disable the H.264 codec", &[]),
        ("codec license", "Show the H.264 codec license", &[]),
        (
            "libs [COMMAND]",
            "Manage the additional libraries of Tumas OS",
            &[],
        ),
        (
            "libs list [--json]",
            "List the available library groups",
            &["Print the list as JSON"],
        ),
        (
            "libs install GROUP...",
            "Install one or more library groups",
            &[],
        ),
        (
            "libs remove GROUP...",
            "Remove one or more library groups",
            &[],
        ),
        (
            "report [--output FILE]",
            "Create a text file with technical data for support",
            &["File to write the report to"],
        ),
    ];
    for &(uso, descrizione, opzioni) in casi {
        let comandi = uso
            .split_whitespace()
            .take_while(|parola| parola.bytes().all(|byte| byte.is_ascii_lowercase()));
        let output = tumas_inglese()
            .args(comandi)
            .arg("--help")
            .output()
            .unwrap();
        assert!(output.status.success(), "{uso}: {output:?}");
        assert!(output.stderr.is_empty(), "{uso}: {output:?}");
        let aiuto = String::from_utf8(output.stdout).unwrap();
        assert!(aiuto.starts_with(descrizione), "{aiuto}");
        assert!(
            aiuto
                .lines()
                .any(|riga| riga == format!("Usage: tumas {uso}")),
            "{aiuto}"
        );
        assert_eq!(
            aiuto.contains("Commands:\n"),
            uso.ends_with("<COMMAND>") || uso.ends_with("[COMMAND]"),
            "{aiuto}"
        );
        let (_, elenco) = aiuto.split_once("Options:\n").unwrap();
        if uso == "compat <COMMAND>" {
            assert!(aiuto.lines().any(|riga| {
                riga.split_whitespace().next() == Some("add")
                    && riga.contains("Install the Microsoft components for Windows programs")
            }));
        }
        if uso.starts_with("compat add ") {
            assert!(elenco.lines().any(|riga| {
                riga.trim_start().starts_with("--accept-license")
                    && riga.ends_with("Accept the licenses without asking")
            }));
            assert!(elenco.lines().any(|riga| {
                riga.trim_start().starts_with("--json") && riga.ends_with("Print the list as JSON")
            }));
        }
        for descrizione in ["Print this help", "Print tumas version"]
            .into_iter()
            .chain(opzioni.iter().copied())
        {
            assert!(
                elenco.lines().any(|riga| riga.ends_with(descrizione)),
                "{aiuto}"
            );
        }
    }
}

#[test]
fn mostra_nome_e_versione_in_inglese() {
    let output = versione(tumas_inglese(), "tumas");
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    assert_eq!(
        output.stdout,
        b"Name: Tumas OS 0.2.3 Alpha\nVersion: 0.2.3.20261209\n"
    );

    let output = tumas_inglese().arg("--version").output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    assert_eq!(
        output.stdout,
        format!("tumas {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
}

#[test]
fn sceglie_la_lingua_dalle_variabili_in_ordine() {
    for (variabili, inglese) in [
        (
            &[("TUMAS_LINGUA", "it"), ("LC_ALL", "en_US.UTF-8")][..],
            false,
        ),
        (
            &[("TUMAS_LINGUA", "EN"), ("LC_ALL", "it_IT.UTF-8")][..],
            true,
        ),
        (
            &[("LC_ALL", "en_US.UTF-8"), ("LC_MESSAGES", "it_IT")][..],
            true,
        ),
        (
            &[
                ("TUMAS_LINGUA", "fr"),
                ("LC_ALL", ""),
                ("LC_MESSAGES", "EN_gb"),
                ("LANG", "it"),
            ][..],
            true,
        ),
        (
            &[("LC_ALL", "C"), ("LC_MESSAGES", "fr"), ("LANG", "en_GB")][..],
            true,
        ),
        (&[("LANG", "fr_FR.UTF-8")][..], true),
        (&[][..], true),
    ] {
        let mut comando = tumas();
        for variabile in ["TUMAS_LINGUA", "LC_ALL", "LC_MESSAGES", "LANG"] {
            comando.env_remove(variabile);
        }
        let output = comando
            .envs(variabili.iter().copied())
            .arg("--help")
            .output()
            .unwrap();
        assert!(output.status.success(), "{variabili:?}: {output:?}");
        assert!(output.stderr.is_empty());
        let aiuto = String::from_utf8(output.stdout).unwrap();
        let uso = if inglese {
            "Usage: tumas [COMMAND]"
        } else {
            "Uso: tumas [COMMAND]"
        };
        assert!(
            aiuto.lines().any(|riga| riga == uso),
            "{variabili:?}: {aiuto}"
        );
    }
}

#[test]
fn rifiuta_comandi_e_opzioni_italiani_in_entrambe_le_lingue() {
    for argomenti in [
        &["versione"][..],
        &["stato"],
        &["theme", "elenco"],
        &["theme", "avvio"],
        &["compat", "stato"],
        &["compat", "lista"],
        &["migra"],
        &["migrate", "trova"],
        &["migrate", "copia"],
        &["install", "--si"],
        &["install", "org.example.App", "--si"],
        &["remove", "--si", "org.example.App"],
        &["migrate", "copy", "--da", "/non-usato"],
        &["migrate", "copy", "--cartelle", "documenti"],
        &["migrate", "copy", "--prova"],
    ] {
        for (mut comando, errore) in [
            (
                tumas(),
                "Argomenti non validi. Usa «tumas --help» per vedere l'aiuto.\n",
            ),
            (
                tumas_inglese(),
                "Invalid arguments. Use \"tumas --help\" to see the help.\n",
            ),
        ] {
            let output = comando.args(argomenti).output().unwrap();
            assert!(!output.status.success(), "{argomenti:?}: {output:?}");
            assert!(output.stdout.is_empty(), "{argomenti:?}: {output:?}");
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                errore,
                "{argomenti:?}"
            );
        }
    }
}

#[test]
fn accetta_le_opzioni_inglesi() {
    for comando in ["install", "remove"] {
        let output = tumas()
            .args([comando, "org.example.App", "--yes"])
            .env("TUMAS_FLATPAK", "/bin/true")
            .output()
            .unwrap();
        assert!(output.status.success(), "{comando}: {output:?}");
        assert!(output.stderr.is_empty());
    }

    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dati/tumas");
    let output = tumas()
        .args(["migrate", "copy", "--from"])
        .arg(&file)
        .args(["--folders", "documenti", "--dry-run"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!("Non è una cartella: {}.\n", file.display())
    );
}
