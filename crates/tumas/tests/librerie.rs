#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{self, Command, Output},
};

use serde_json::{Value, json};

const COMPAT: [&str; 4] = [
    "fuse-libs",
    "libxcrypt-compat",
    "ncurses-compat-libs",
    "libnsl",
];
const SCRIPT: &str = r#"#!/bin/sh
[ "$#" -eq 2 ] && [ "$1" = status ] && [ "$2" = --json ] || exit 99
printf '%s\n' "$*" >> "$0.chiamate"
cat "$0.json"
"#;

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str, deployments: &[Value]) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-libs-{}-{nome}", process::id()));
        fs::create_dir(&cartella).unwrap();
        let prova = Self(cartella);
        let programma = prova.0.join("rpm-ostree");
        fs::write(&programma, SCRIPT).unwrap();
        fs::set_permissions(programma, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(
            prova.0.join("rpm-ostree.json"),
            json!({"deployments": deployments}).to_string(),
        )
        .unwrap();
        prova
    }

    fn esegui(&self, lingua: &str, argomenti: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tumas"))
            .args(argomenti)
            .env("TUMAS_LINGUA", lingua)
            .env("TUMAS_RPM_OSTREE", self.0.join("rpm-ostree"))
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}", self.0.join("bus-assente").display()),
            )
            .output()
            .unwrap()
    }

    fn elenco(&self, lingua: &str, argomenti: &[&str]) -> String {
        let output = self.esegui(lingua, argomenti);
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn deployment(booted: bool, pacchetti: Option<&[&str]>) -> Value {
    let mut dati = json!({"booted": booted, "checksum": "abc123", "osname": "tumas"});
    if let Some(pacchetti) = pacchetti {
        dati["requested-packages"] = json!(pacchetti);
    }
    dati
}

#[test]
fn mostra_tutti_gli_stati_e_i_testi_nelle_due_lingue() {
    let avviati = [COMPAT.as_slice(), &["java-25-openjdk", "winetricks"]].concat();
    let prossimi = [
        COMPAT.as_slice(),
        &[
            "python3-pip",
            "pipx",
            "python3-tkinter",
            "winetricks",
            "cabextract",
        ],
    ]
    .concat();
    let prova = Prova::nuova(
        "stati",
        &[
            deployment(false, Some(&prossimi)),
            deployment(true, Some(&avviati)),
        ],
    );
    assert_eq!(
        prova
            .elenco("it", &["libs", "list"])
            .lines()
            .collect::<Vec<_>>(),
        [
            "GRUPPO\tDESCRIZIONE\tDIMENSIONE\tSTATO",
            "compat\tLibrerie per AppImage e programmi Linux meno recenti\t\tinstallato",
            "python\tStrumenti per installare programmi Python\t\tpronto, serve un riavvio",
            "java\tJava 25\tcirca 240 MB\ttolto al prossimo riavvio",
            "dotnet\t.NET 10 per programmi Linux\tcirca 80 MB\tnon installato",
            "opencl\tCalcolo sulla scheda grafica con OpenCL\tcirca 220 MB\tnon installato",
            "gtk2\tProgrammi GTK 2\t\tnon installato",
            "qt5\tProgrammi Qt 5\t\tnon installato",
            "windows\tComponenti aggiuntivi per i programmi Windows\t\tinstallato in parte",
            "Per installare un gruppo di librerie: tumas libs install GROUP",
            "Alcune modifiche saranno attive dopo il riavvio.",
        ]
    );
    assert_eq!(
        prova
            .elenco("en", &["libs", "list"])
            .lines()
            .collect::<Vec<_>>(),
        [
            "GROUP\tDESCRIPTION\tSIZE\tSTATUS",
            "compat\tLibraries for AppImage and older Linux programs\t\tinstalled",
            "python\tTools to install Python programs\t\tready, reboot needed",
            "java\tJava 25\tabout 240 MB\tremoved at the next reboot",
            "dotnet\t.NET 10 for Linux programs\tabout 80 MB\tnot installed",
            "opencl\tGraphics card computing with OpenCL\tabout 220 MB\tnot installed",
            "gtk2\tGTK 2 programs\t\tnot installed",
            "qt5\tQt 5 programs\t\tnot installed",
            "windows\tExtra components for Windows programs\t\tpartly installed",
            "To install a library group: tumas libs install GROUP",
            "Some changes will take effect after the reboot.",
        ]
    );
}

#[test]
fn legge_un_solo_deployment_con_o_senza_pacchetti_richiesti() {
    let prova = Prova::nuova("uno", &[deployment(true, Some(&["gtk2", "winetricks"]))]);
    let elenco = prova.elenco("it", &["libs"]);
    assert_eq!(elenco, prova.elenco("it", &["libs", "list"]));
    assert!(elenco.contains("gtk2\tProgrammi GTK 2\t\tinstallato\n"));
    assert!(elenco.contains(
        "windows\tComponenti aggiuntivi per i programmi Windows\t\tinstallato in parte\n"
    ));
    assert!(elenco.ends_with("Per installare un gruppo di librerie: tumas libs install GROUP\n"));
    assert_eq!(
        fs::read_to_string(prova.0.join("rpm-ostree.chiamate")).unwrap(),
        "status --json\nstatus --json\n"
    );

    let prova = Prova::nuova("assenti", &[deployment(true, None)]);
    let elenco = prova.elenco("en", &["libs"]);
    assert_eq!(
        elenco
            .lines()
            .skip(1)
            .take(8)
            .filter(|riga| riga.ends_with("\tnot installed"))
            .count(),
        8
    );
    assert!(elenco.ends_with("To install a library group: tumas libs install GROUP\n"));
}

#[test]
fn ignora_i_pacchetti_del_deployment_di_rollback() {
    let prova = Prova::nuova(
        "rollback",
        &[
            deployment(true, Some(&["gtk2"])),
            deployment(false, Some(&["java-25-openjdk"])),
        ],
    );
    let elenco = prova.elenco("it", &["libs"]);
    assert!(elenco.contains("gtk2\tProgrammi GTK 2\t\tinstallato\n"));
    assert!(elenco.contains("java\tJava 25\tcirca 240 MB\tnon installato\n"));
    assert!(elenco.ends_with("Per installare un gruppo di librerie: tumas libs install GROUP\n"));
}

#[test]
fn gli_errori_di_status_non_producono_un_elenco_parziale() {
    let prova = Prova::nuova("errori", &[deployment(false, None)]);
    for (caso, messaggio) in [
        (
            "senza avviata",
            "rpm-ostree non riporta l'immagine avviata.",
        ),
        ("json non valido", "output di rpm-ostree non valido:"),
        ("programma assente", "rpm-ostree non trovato"),
    ] {
        match caso {
            "json non valido" => fs::write(prova.0.join("rpm-ostree.json"), "{").unwrap(),
            "programma assente" => fs::remove_file(prova.0.join("rpm-ostree")).unwrap(),
            _ => {}
        }
        let libs = prova.esegui("it", &["libs"]);
        let stato = prova.esegui("it", &["status"]);
        assert!(!libs.status.success() && libs.stdout.is_empty(), "{libs:?}");
        assert_eq!(libs.stderr, stato.stderr);
        assert!(
            String::from_utf8(libs.stderr)
                .unwrap()
                .starts_with(messaggio)
        );
    }
}

#[test]
fn rifiuta_gruppi_sbagliati_con_l_elenco_localizzato() {
    let prova = Prova::nuova("nomi", &[]);
    for (lingua, nessuno, validi) in [
        (
            "it",
            "Indica almeno un gruppo di librerie.",
            "Gruppi di librerie validi",
        ),
        (
            "en",
            "Name at least one library group.",
            "Valid library groups",
        ),
    ] {
        for (comando, nome) in [
            ("install", None),
            ("install", Some("foo")),
            ("install", Some("winetricks")),
            ("install", Some("gtk2 ")),
            ("install", Some("/percorso")),
            ("install", Some("http://esempio.invalid")),
            ("remove", Some("foo")),
        ] {
            let mut argomenti = vec!["libs", comando];
            argomenti.extend(nome);
            let output = prova.esegui(lingua, &argomenti);
            assert!(
                !output.status.success() && output.stdout.is_empty(),
                "{output:?}"
            );
            let errore = match (lingua, nome) {
                ("it", Some(nome)) => format!("Gruppo di librerie sconosciuto: «{nome}»."),
                (_, Some(nome)) => format!(r#"Unknown library group: "{nome}"."#),
                (_, None) => nessuno.into(),
            };
            assert_eq!(
                String::from_utf8(output.stderr).unwrap(),
                format!(
                    "{errore}\n{validi}: compat, python, java, dotnet, opencl, gtk2, qt5, windows.\n"
                )
            );
        }
    }
    let output = prova.esegui("it", &["libs", "install", "--opzione"]);
    assert!(
        !output.status.success() && output.stdout.is_empty(),
        "{output:?}"
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Argomenti non validi. Usa «tumas --help» per vedere l'aiuto.\n"
    );
    assert!(!prova.0.join("rpm-ostree.chiamate").exists());
}
