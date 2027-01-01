#![cfg(unix)]

mod comune;

use std::{
    env, fs,
    path::PathBuf,
    process::{self, Command, Output},
};

use serde_json::{Value, json};
use servizio::librerie::GRUPPI;

const COMPAT: [&str; 5] = [
    "fuse",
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
        comune::crea_programma(&programma, SCRIPT);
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
        &["python3-pip", "pipx", "python3-tkinter", "winetricks"],
    ]
    .concat();
    let prova = Prova::nuova(
        "stati",
        &[
            deployment(false, Some(&prossimi)),
            deployment(true, Some(&avviati)),
        ],
    );
    let italiano = [
        "GRUPPO   DESCRIZIONE                                           DIMENSIONE    STATO",
        "compat   Librerie per AppImage e programmi Linux meno recenti                installato",
        "python   Strumenti per installare programmi Python                           pronto, serve un riavvio",
        "java     Java 25                                                             tolto al prossimo riavvio",
        "dotnet   .NET 10 per programmi Linux                           circa 80 MB   non installato",
        "opencl   Calcolo sulla scheda grafica con OpenCL               circa 270 MB  non installato",
        "gtk2     Programmi GTK 2                                                     non installato",
        "qt5      Programmi Qt 5                                        circa 180 MB  non installato",
        "windows  Componenti aggiuntivi per i programmi Windows                       installato in parte",
        "Per installare un gruppo di librerie: tumas libs install GRUPPO",
        "Alcune modifiche saranno attive dopo il riavvio.",
    ];
    let inglese = [
        "GROUP    DESCRIPTION                                      SIZE          STATUS",
        "compat   Libraries for AppImage and older Linux programs                installed",
        "python   Tools to install Python programs                               ready, reboot needed",
        "java     Java 25                                                        removed at the next reboot",
        "dotnet   .NET 10 for Linux programs                       about 80 MB   not installed",
        "opencl   Graphics card computing with OpenCL              about 270 MB  not installed",
        "gtk2     GTK 2 programs                                                 not installed",
        "qt5      Qt 5 programs                                    about 180 MB  not installed",
        "windows  Extra components for Windows programs                          partly installed",
        "To install a library group: tumas libs install GROUP",
        "Some changes will take effect after the reboot.",
    ];
    for (lingua, atteso, stati) in [
        (
            "it",
            italiano,
            [
                "STATO",
                "installato",
                "pronto, serve un riavvio",
                "tolto al prossimo riavvio",
                "non installato",
                "non installato",
                "non installato",
                "non installato",
                "installato in parte",
            ],
        ),
        (
            "en",
            inglese,
            [
                "STATUS",
                "installed",
                "ready, reboot needed",
                "removed at the next reboot",
                "not installed",
                "not installed",
                "not installed",
                "not installed",
                "partly installed",
            ],
        ),
    ] {
        let elenco = prova.elenco(lingua, &["libs", "list"]);
        assert_eq!(elenco, format!("{}\n", atteso.join("\n")));
        assert!(!elenco.contains('\t'));
        assert!(elenco.lines().all(|riga| !riga.ends_with(' ')));
        let colonna_stato = elenco.lines().next().unwrap().find(stati[0]).unwrap();
        let colonna: Vec<_> = elenco
            .lines()
            .take(stati.len())
            .map(|riga| &riga[colonna_stato..])
            .collect();
        assert_eq!(colonna, stati);
    }
}

#[test]
fn mostra_tutti_gli_stati_json_nelle_due_lingue() {
    let avviati = [COMPAT.as_slice(), &["java-25-openjdk", "winetricks"]].concat();
    let prossimi = [
        COMPAT.as_slice(),
        &["python3-pip", "pipx", "python3-tkinter", "winetricks"],
    ]
    .concat();
    let prova = Prova::nuova(
        "stati-json",
        &[
            deployment(false, Some(&prossimi)),
            deployment(true, Some(&avviati)),
        ],
    );
    let stati = [
        "installato",
        "pronto",
        "tolto",
        "non-installato",
        "non-installato",
        "non-installato",
        "non-installato",
        "parziale",
    ];
    let dimensioni = [None, None, None, Some(80), Some(270), None, Some(180), None];
    for (lingua, compat) in [
        ("it", "Librerie per AppImage e programmi Linux meno recenti"),
        ("en", "Libraries for AppImage and older Linux programs"),
    ] {
        let righe: Vec<Value> =
            serde_json::from_str(&prova.elenco(lingua, &["libs", "list", "--json"])).unwrap();
        assert_eq!(righe.len(), GRUPPI.len());
        assert_eq!(righe[0]["descrizione"], compat);
        for (indice, (riga, gruppo)) in righe.iter().zip(&GRUPPI).enumerate() {
            assert_eq!(riga.as_object().unwrap().len(), 5);
            assert!(riga["descrizione"].is_string());
            assert_eq!(riga["nome"], gruppo.nome);
            assert_eq!(riga["dimensione_mb"], json!(dimensioni[indice]));
            assert_eq!(riga["stato"], stati[indice]);
            assert_eq!(riga["pacchetti"], json!(gruppo.pacchetti));
        }
    }
}

#[test]
fn mostra_lo_stato_di_compat_al_prossimo_riavvio() {
    let completo = COMPAT.as_slice();
    let senza_fuse = &COMPAT[1..];
    for (caso, avviati, prossimi, stato, testo, avviso) in [
        (
            "compat-completato",
            senza_fuse,
            completo,
            "pronto",
            "pronto, serve un riavvio",
            true,
        ),
        (
            "compat-rimosso-da-parziale",
            senza_fuse,
            &[],
            "tolto",
            "tolto al prossimo riavvio",
            true,
        ),
        (
            "compat-senza-fuse-al-riavvio",
            completo,
            senza_fuse,
            "parziale",
            "installato in parte",
            false,
        ),
        (
            "compat-ancora-parziale",
            senza_fuse,
            senza_fuse,
            "parziale",
            "installato in parte",
            false,
        ),
    ] {
        let prova = Prova::nuova(
            caso,
            &[
                deployment(false, Some(prossimi)),
                deployment(true, Some(avviati)),
            ],
        );
        let righe: Vec<Value> =
            serde_json::from_str(&prova.elenco("it", &["libs", "list", "--json"])).unwrap();
        assert_eq!(righe.len(), GRUPPI.len(), "{caso}");
        assert_eq!(righe[0]["nome"], "compat", "{caso}");
        assert_eq!(righe[0]["stato"], stato, "{caso}");
        assert!(
            righe[1..]
                .iter()
                .all(|riga| riga["stato"] == "non-installato"),
            "{caso}: {righe:?}"
        );

        let elenco = prova.elenco("it", &["libs", "list"]);
        let riga_compat = elenco
            .lines()
            .find(|riga| riga.starts_with("compat "))
            .unwrap();
        assert!(riga_compat.ends_with(testo), "{caso}: {riga_compat}");
        assert_eq!(
            elenco
                .lines()
                .any(|riga| riga == "Alcune modifiche saranno attive dopo il riavvio."),
            avviso,
            "{caso}: {elenco}"
        );
    }
}

#[test]
fn il_gruppo_compat_installato_in_parte_indica_il_pacchetto_mancante() {
    let vecchio_compat = [
        "fuse-libs",
        "libxcrypt-compat",
        "ncurses-compat-libs",
        "libnsl",
    ];
    let prova = Prova::nuova(
        "compat-parziale",
        &[deployment(true, Some(&vecchio_compat))],
    );
    for (lingua, descrizione, atteso) in [
        (
            "it",
            "Librerie per AppImage e programmi Linux meno recenti",
            "installato in parte",
        ),
        (
            "en",
            "Libraries for AppImage and older Linux programs",
            "partly installed",
        ),
    ] {
        let elenco = prova.elenco(lingua, &["libs", "list"]);
        assert!(
            elenco.contains(&format!("compat   {descrizione}                {atteso}\n")),
            "{elenco}"
        );
        let righe: Vec<Value> =
            serde_json::from_str(&prova.elenco(lingua, &["libs", "list", "--json"])).unwrap();
        assert_eq!(righe[0]["nome"], "compat");
        assert_eq!(righe[0]["stato"], "parziale");
        assert_eq!(righe[0]["pacchetti"], json!(COMPAT));
    }
}

#[test]
fn gli_errori_di_rpm_ostree_lasciano_stdout_json_vuoto() {
    let prova = Prova::nuova("errori-json", &[]);
    comune::crea_programma(
        &prova.0.join("rpm-ostree"),
        "#!/bin/sh\necho errore >&2\nexit 4\n",
    );
    for lingua in ["it", "en"] {
        let testo = prova.esegui(lingua, &["libs", "list"]);
        let json = prova.esegui(lingua, &["libs", "list", "--json"]);
        assert_eq!(json.status.code(), Some(1));
        assert_eq!(json.status, testo.status);
        assert!(json.stdout.is_empty(), "{json:?}");
        assert!(!json.stderr.is_empty());
        assert_eq!(json.stderr, testo.stderr);
    }
}

#[test]
fn mostra_l_opzione_json_nell_aiuto_di_list() {
    let prova = Prova::nuova("aiuto-json", &[]);
    for (lingua, uso, opzione) in [
        ("it", "Uso", "Stampa l'elenco in formato JSON"),
        ("en", "Usage", "Print the list as JSON"),
    ] {
        let aiuto = prova.elenco(lingua, &["libs", "list", "-h"]);
        assert!(
            aiuto.contains(&format!("{uso}: tumas libs list [--json]\n")),
            "{aiuto}"
        );
        assert!(aiuto.contains(opzione), "{aiuto}");
    }
}

#[test]
fn legge_un_solo_deployment_con_o_senza_pacchetti_richiesti() {
    let prova = Prova::nuova("uno", &[deployment(true, Some(&["gtk2", "winetricks"]))]);
    let elenco = prova.elenco("it", &["libs"]);
    assert_eq!(elenco, prova.elenco("it", &["libs", "list"]));
    assert!(elenco.contains(
        "gtk2     Programmi GTK 2                                                     installato\n"
    ));
    assert!(elenco.contains(
        "windows  Componenti aggiuntivi per i programmi Windows                       installato in parte\n"
    ));
    assert!(elenco.ends_with("Per installare un gruppo di librerie: tumas libs install GRUPPO\n"));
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
            .filter(|riga| riga.ends_with("not installed"))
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
    assert!(elenco.contains(
        "gtk2     Programmi GTK 2                                                     installato\n"
    ));
    assert!(elenco.contains("java     Java 25                                                             non installato\n"));
    assert!(elenco.ends_with("Per installare un gruppo di librerie: tumas libs install GRUPPO\n"));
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
