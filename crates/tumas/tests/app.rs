#![cfg(unix)]

use std::{
    env, fs, io,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{self, Command, Output},
};

const ID: &str = "org.gnome.Calculator";
const INTESTAZIONE: &str = "ID\tNome\tVersione\tOrigine\n";
const COLONNE: &str = "--columns=application,name,version,origin";

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-app-{}-{nome}", process::id()));
        fs::create_dir(&cartella).unwrap();
        let prova = Self(cartella);
        let flatpak = prova.0.join("flatpak");
        fs::write(
            &flatpak,
            r#"#!/bin/sh
printf '%s\n' "$@" > "$TUMAS_ARGOMENTI"
if [ "${TUMAS_USCITA_STDOUT+x}" ]; then
    cat "$TUMAS_USCITA_STDOUT"
fi
if [ "${TUMAS_USCITA_STDERR+x}" ]; then
    printf '%s' "$TUMAS_USCITA_STDERR" >&2
fi
exit "${TUMAS_USCITA-0}"
"#,
        )
        .unwrap();
        fs::set_permissions(flatpak, fs::Permissions::from_mode(0o700)).unwrap();
        prova
    }

    fn comando(&self, argomenti: &[&str]) -> Command {
        let registro = self.0.join("argomenti");
        if let Err(errore) = fs::remove_file(&registro) {
            assert_eq!(errore.kind(), io::ErrorKind::NotFound);
        }
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .args(argomenti)
            .env("TUMAS_LINGUA", "it")
            .env("TUMAS_FLATPAK", self.0.join("flatpak"))
            .env("TUMAS_ARGOMENTI", registro)
            .env_remove("TUMAS_USCITA")
            .env_remove("TUMAS_USCITA_STDOUT")
            .env_remove("TUMAS_USCITA_STDERR");
        comando
    }

    fn esegui(&self, argomenti: &[&str]) -> Output {
        self.comando(argomenti).output().unwrap()
    }

    fn con_stdout(&self, argomenti: &[&str], contenuto: &[u8]) -> Output {
        let file = self.0.join("stdout");
        fs::write(&file, contenuto).unwrap();
        self.comando(argomenti)
            .env("TUMAS_USCITA_STDOUT", file)
            .output()
            .unwrap()
    }

    fn verifica_argomenti(&self, attesi: &[&str]) {
        let registro = fs::read_to_string(self.0.join("argomenti")).unwrap();
        assert_eq!(registro.lines().collect::<Vec<_>>(), attesi);
    }

    fn verifica_nessuna_chiamata(&self) {
        assert!(!self.0.join("argomenti").exists());
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn verifica_successo(output: Output, stdout: &[u8]) {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, stdout);
    assert!(output.stderr.is_empty(), "{output:?}");
}

fn verifica_errore(output: Output, codice: i32) -> String {
    assert_eq!(output.status.code(), Some(codice), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn installa_con_e_senza_conferma() {
    let prova = Prova::nuova("install");
    verifica_successo(prova.esegui(&["install", ID]), b"");
    prova.verifica_argomenti(&["install", "--system", "flathub", "--", ID]);

    for argomenti in [["install", "--yes", ID], ["install", ID, "--yes"]] {
        verifica_successo(prova.esegui(&argomenti), b"");
        prova.verifica_argomenti(&[
            "install",
            "--system",
            "--noninteractive",
            "flathub",
            "--",
            ID,
        ]);
    }
}

#[test]
fn rimuove_con_e_senza_conferma() {
    let prova = Prova::nuova("remove");
    verifica_successo(prova.esegui(&["remove", ID]), b"");
    prova.verifica_argomenti(&["uninstall", "--system", "--", ID]);

    for argomenti in [["remove", "--yes", ID], ["remove", ID, "--yes"]] {
        verifica_successo(prova.esegui(&argomenti), b"");
        prova.verifica_argomenti(&["uninstall", "--system", "--noninteractive", "--", ID]);
    }
}

#[test]
fn accetta_identificativi_validi() {
    let prova = Prova::nuova("id-validi");
    let id_lungo = format!("a.b.{}", "c".repeat(251));
    for id in [
        ID,
        "a.b.c",
        "_a.b.c",
        "org.example.App_1",
        "org.example.App-1",
        &id_lungo,
    ] {
        verifica_successo(prova.esegui(&["install", id]), b"");
        prova.verifica_argomenti(&["install", "--system", "flathub", "--", id]);
    }
}

#[test]
fn rifiuta_identificativi_non_validi() {
    let prova = Prova::nuova("id-non-validi");
    let id_lungo = format!("a.b.{}", "c".repeat(252));
    for id in [
        "org.example",
        "org..App",
        "org.1app.App",
        "-org.example.App",
        "org.example.-App",
        "org.exa mple.App",
        "org.example.App!",
        &id_lungo,
    ] {
        for comando in ["install", "remove"] {
            let errore = verifica_errore(prova.esegui(&[comando, id]), 1);
            let mut righe = errore.lines();
            assert_eq!(
                righe.next().unwrap(),
                format!("Identificativo Flatpak non valido: {id}")
            );
            let regola = righe.next().unwrap();
            assert!(regola.contains("almeno tre parti"));
            assert!(regola.contains("trattino basso"));
            assert!(regola.contains("cominciare con una cifra o un trattino"));
            assert!(righe.next().is_none());
            prova.verifica_nessuna_chiamata();
        }
    }
}

#[test]
fn cerca_con_testi_validi() {
    let prova = Prova::nuova("testi-validi");
    for testo in ["calcolatrice", "editor di testo", &"é".repeat(100)] {
        verifica_successo(prova.esegui(&["search", testo]), b"");
        prova.verifica_argomenti(&["search", "--", testo]);
    }
}

#[test]
fn rifiuta_testi_di_ricerca_non_validi() {
    let prova = Prova::nuova("testi-non-validi");
    for (testo, motivo) in [
        ("", "non può essere vuoto."),
        (&"é".repeat(101), "supera i 100 caratteri."),
        ("-calcolatrice", "non può cominciare con un trattino."),
    ] {
        let errore = verifica_errore(prova.esegui(&["search", testo]), 1);
        assert_eq!(errore, format!("Testo di ricerca non valido: {motivo}\n"));
        prova.verifica_nessuna_chiamata();
    }
}

#[test]
fn propaga_il_codice_di_install_e_remove() {
    let prova = Prova::nuova("esito-modifiche");
    for (comando, messaggio) in [
        ("install", "Installazione non riuscita"),
        ("remove", "Rimozione non riuscita"),
    ] {
        let output = prova
            .comando(&[comando, ID])
            .env("TUMAS_USCITA", "42")
            .output()
            .unwrap();
        assert_eq!(
            verifica_errore(output, 42),
            format!("{messaggio}: flatpak è uscito con codice 42.\n")
        );
    }
}

#[test]
fn propaga_il_codice_e_il_dettaglio_di_list_e_search() {
    let prova = Prova::nuova("esito-letture");
    for (argomenti, codice, messaggio) in [
        (&["list"][..], 3, "Lettura delle applicazioni non riuscita"),
        (&["search", "editor"][..], 4, "Ricerca non riuscita"),
    ] {
        for (stderr, dettaglio) in [
            ("", ""),
            ("  Dettaglio di flatpak \t\n\n", "  Dettaglio di flatpak\n"),
        ] {
            let output = prova
                .comando(argomenti)
                .env("TUMAS_USCITA", codice.to_string())
                .env("TUMAS_USCITA_STDERR", stderr)
                .output()
                .unwrap();
            assert_eq!(
                verifica_errore(output, codice),
                format!("{messaggio}: flatpak è uscito con codice {codice}.\n{dettaglio}")
            );
        }
    }
}

#[test]
fn segnala_flatpak_interrotto() {
    let prova = Prova::nuova("interruzione");
    fs::write(prova.0.join("flatpak"), "#!/bin/sh\nkill -TERM \"$$\"\n").unwrap();
    for (argomenti, messaggio) in [
        (&["install", ID][..], "Installazione non riuscita"),
        (&["remove", ID][..], "Rimozione non riuscita"),
        (&["list"][..], "Lettura delle applicazioni non riuscita"),
        (&["search", "editor"][..], "Ricerca non riuscita"),
    ] {
        let errore = verifica_errore(prova.esegui(argomenti), 1);
        assert_eq!(
            errore,
            format!("{messaggio}: flatpak è stato interrotto.\n")
        );
    }
}

#[test]
fn formatta_le_applicazioni_installate() {
    let prova = Prova::nuova("elenco");
    let output = prova.con_stdout(
        &["list"],
        b"org.gnome.Calculator\tCalcolatrice\t48.0\tflathub\n\norg.example.Editor\tEditor di testo\t\tflathub\n",
    );
    let atteso = format!(
        "{INTESTAZIONE}org.gnome.Calculator\tCalcolatrice\t48.0\tflathub\n\
         org.example.Editor\tEditor di testo\tsconosciuta\tflathub\n"
    );
    verifica_successo(output, atteso.as_bytes());
    prova.verifica_argomenti(&["list", "--app", COLONNE]);
    let inglese = prova
        .comando(&["list"])
        .env("TUMAS_LINGUA", "en")
        .env("TUMAS_USCITA_STDOUT", prova.0.join("stdout"))
        .output()
        .unwrap();
    verifica_successo(inglese, atteso.as_bytes());

    verifica_successo(prova.esegui(&["list"]), INTESTAZIONE.as_bytes());
}

#[test]
fn rifiuta_un_elenco_con_colonne_mancanti() {
    let prova = Prova::nuova("elenco-non-valido");
    let output = prova.con_stdout(
        &["list"],
        b"org.gnome.Calculator\tCalcolatrice\t48.0\tflathub\n\norg.example.Editor\tEditor\t1.0\n",
    );
    assert_eq!(
        verifica_errore(output, 1),
        "output di flatpak list non valido alla riga 3: attesi 4 campi, trovati 3\n"
    );
}

#[test]
fn stampa_la_ricerca_senza_modifiche() {
    let prova = Prova::nuova("risultati");
    let risultati = b"\nCalcolatrice\torg.gnome.Calculator\nEditor\torg.example.Editor\t\xFF";
    verifica_successo(
        prova.con_stdout(&["search", "editor"], risultati),
        risultati,
    );
}

#[test]
fn segnala_flatpak_non_trovato() {
    let prova = Prova::nuova("non-trovato");
    let output = prova
        .comando(&["list"])
        .env("TUMAS_FLATPAK", prova.0.join("inesistente"))
        .output()
        .unwrap();
    assert!(verifica_errore(output, 1).starts_with("flatpak non trovato: "));
    prova.verifica_nessuna_chiamata();
}

#[test]
fn mostra_solo_l_uso_quando_manca_l_argomento() {
    let prova = Prova::nuova("uso");
    for (argomenti, uso) in [
        (&["install"][..], "Uso: tumas install ID [--yes]\n"),
        (&["install", "--yes"][..], "Uso: tumas install ID [--yes]\n"),
        (&["remove"][..], "Uso: tumas remove ID [--yes]\n"),
        (&["remove", "--yes"][..], "Uso: tumas remove ID [--yes]\n"),
        (&["search"][..], "Uso: tumas search TEXT\n"),
    ] {
        assert_eq!(verifica_errore(prova.esegui(argomenti), 1), uso);
        prova.verifica_nessuna_chiamata();
    }
}

#[test]
fn segnala_in_inglese_gli_errori_di_flatpak() {
    let prova = Prova::nuova("errori-inglese");
    for (argomenti, messaggio) in [
        (&["install", ID][..], "Installation failed"),
        (&["remove", ID][..], "Removal failed"),
        (&["list"][..], "Reading applications failed"),
        (&["search", "editor"][..], "Search failed"),
    ] {
        let output = prova
            .comando(argomenti)
            .env("TUMAS_LINGUA", "en")
            .env("TUMAS_USCITA", "42")
            .output()
            .unwrap();
        assert_eq!(
            verifica_errore(output, 42),
            format!("{messaggio}: flatpak exited with code 42.\n")
        );
    }
}

#[test]
fn segnala_in_inglese_gli_argomenti_non_validi() {
    let prova = Prova::nuova("argomenti-inglese");
    for (argomenti, messaggio) in [
        (
            ["install", "org.example"],
            "Invalid Flatpak ID: org.example\n\
             Use at most 255 bytes and at least three dot-separated parts, with only ASCII letters, \
             ASCII digits, underscore or hyphen. No part may start with a digit or hyphen.\n",
        ),
        (["search", ""], "Invalid search text: it cannot be empty.\n"),
    ] {
        let output = prova
            .comando(&argomenti)
            .env("TUMAS_LINGUA", "en")
            .output()
            .unwrap();
        assert_eq!(verifica_errore(output, 1), messaggio);
        prova.verifica_nessuna_chiamata();
    }
}
