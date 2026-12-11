use std::{path::Path, process::Command};

fn tumas() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tumas"))
}

fn versione(file: &str) -> std::process::Output {
    let percorso = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/dati")
        .join(file);
    tumas()
        .arg("versione")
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
        let output = versione(file);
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
        let output = versione(file);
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
    assert!(aiuto.contains("Uso: tumas [COMANDO]"));
    assert!(aiuto.contains("Comandi:\n  versione"));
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
        "update", "rollback", "theme", "install", "remove", "list", "search", "compat", "migra",
        "hardware",
    ] {
        assert!(
            aiuto
                .lines()
                .any(|riga| riga.split_whitespace().next() == Some(comando))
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
            "Uso: tumas compat <COMANDO>",
            "Esegue programmi Windows e mostra il supporto disponibile",
        ),
        (
            &["compat", "run", "-h"][..],
            "Uso: tumas compat run FILE [ARGOMENTI...]",
            "Esegue un programma Windows con Bottles o Wine",
        ),
        (
            &["compat", "stato", "-h"][..],
            "Uso: tumas compat stato [--json]",
            "Mostra lo stato del supporto per i programmi Windows",
        ),
        (
            &["compat", "lista", "-h"][..],
            "Uso: tumas compat lista [TESTO] [--json]",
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
    ] {
        let output = tumas().args(argomenti).output().unwrap();
        assert!(output.status.success(), "{argomenti:?}: {output:?}");
        assert!(output.stderr.is_empty(), "{argomenti:?}: {output:?}");
        let aiuto = String::from_utf8(output.stdout).unwrap();
        assert!(aiuto.lines().any(|riga| riga == uso), "{aiuto}");
        assert!(aiuto.contains(descrizione), "{aiuto}");
        if argomenti == ["compat", "-h"] {
            let (_, comandi) = aiuto.split_once("Comandi:\n").unwrap();
            for comando in ["run", "stato", "lista", "dualboot", "vm"] {
                assert!(
                    comandi
                        .lines()
                        .any(|riga| { riga.split_whitespace().next() == Some(comando) })
                );
            }
        }
        if argomenti == ["compat", "stato", "-h"] {
            let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
            assert!(opzioni.lines().any(|riga| {
                riga.trim_start().starts_with("--json")
                    && riga.contains("Stampa lo stato in formato JSON")
            }));
        }
        if argomenti == ["compat", "lista", "-h"] {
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
    }
}

#[test]
fn mostra_aiuto_dei_comandi_migra() {
    let output = tumas().args(["migra", "-h"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    let uso = "Uso: tumas migra <COMANDO>";
    assert!(aiuto.lines().any(|riga| riga == uso));
    assert!(aiuto.contains("Copia i file da Windows a Tumas OS"));
    assert!(aiuto.contains("Comandi:\n  trova"));
    assert!(
        aiuto
            .lines()
            .any(|riga| riga.trim_start().starts_with("copia "))
    );

    let output = tumas().args(["migra", "trova", "-h"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    let uso = "Uso: tumas migra trova [--json]";
    assert!(aiuto.lines().any(|riga| riga == uso));
    assert!(aiuto.contains("Elenca i profili utente di Windows"));
    let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
    assert!(
        opzioni
            .lines()
            .any(|riga| riga.trim_start().starts_with("--json"))
    );
    assert!(aiuto.contains("Stampa l'elenco in formato JSON"));

    let argomenti = &["migra", "copia", "-h"];
    let output = tumas().args(argomenti).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    let uso = "Uso: tumas migra copia --da CARTELLA_PROFILO [--onedrive] [--cartelle ELENCO] [--prova] [--json]";
    assert!(aiuto.lines().any(|riga| riga == uso));
    assert!(aiuto.contains("Copia i file del profilo Windows nelle cartelle utente"));
    let (_, opzioni) = aiuto.split_once("Opzioni:\n").unwrap();
    for (opzione, descrizione) in [
        ("--da", "Cartella del profilo utente di Windows da copiare"),
        (
            "--cartelle",
            "Cartelle da copiare, separate da virgole: scrivania, documenti, immagini, musica, video, scaricati",
        ),
        (
            "--prova",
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
            "Uso: tumas install ID [--si]",
            "Installa un'applicazione da Flathub",
        ),
        (
            "remove",
            "Uso: tumas remove ID [--si]",
            "Rimuove un'applicazione installata",
        ),
        (
            "list",
            "Uso: tumas list",
            "Elenca le applicazioni installate",
        ),
        (
            "search",
            "Uso: tumas search TESTO",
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
                riga.trim_start().starts_with("--si")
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
    for comando in ["elenco", "set", "avvio"] {
        assert!(
            aiuto
                .lines()
                .any(|riga| riga.split_whitespace().next() == Some(comando))
        );
    }

    let output = tumas().args(["theme", "avvio", "--help"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let aiuto = String::from_utf8(output.stdout).unwrap();
    assert!(aiuto.contains("Uso: tumas theme avvio PALETTE {chiaro,scuro}"));
}

#[test]
fn avvio_rifiuta_auto_su_stderr() {
    let output = tumas()
        .args(["theme", "avvio", "tumas-it", "auto"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Variante sconosciuta: auto\nUso: tumas theme avvio PALETTE {chiaro,scuro}\n"
    );
}
