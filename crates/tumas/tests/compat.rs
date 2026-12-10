#![cfg(unix)]

use std::{
    env, fs, io,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{self, Command, Output},
};

const BOTTLES: &str = "com.usebottles.bottles";
const STEAM: &str = "com.valvesoftware.Steam";
const HEROIC: &str = "com.heroicgameslauncher.hgl";
const SUGGERIMENTO: &str = "Suggerimento: per gestire i programmi Windows si può installare Bottles con «tumas install com.usebottles.bottles».\n";
const ERRORE_ARGOMENTI: &str =
    "Gli argomenti aggiuntivi sono ammessi solo per i file .exe eseguiti con Wine.\n";

const FLATPAK: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    printf '%s\n' "$@"
} >> "$TUMAS_ARGOMENTI_FLATPAK"

case "$1" in
    info)
        case "$2" in
            --user) installati="$TUMAS_FLATPAK_UTENTE" ;;
            --system) installati="$TUMAS_FLATPAK_SISTEMA" ;;
            *) exit 2 ;;
        esac
        printf '%s\n' "$installati" | grep -Fxq -- "$3"
        exit "$?"
        ;;
    run)
        if [ "$TUMAS_FLATPAK_INTERROTTO" = 1 ]; then
            kill -TERM "$$"
        fi
        exit "${TUMAS_FLATPAK_USCITA-0}"
        ;;
    *) exit 2 ;;
esac
"#;

const WINE: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    printf '%s\n' "$@"
} >> "$TUMAS_ARGOMENTI_WINE"

if [ "$1" = --version ]; then
    printf '%s\n' "${TUMAS_WINE_VERSION-wine-11.0}"
    exit "${TUMAS_WINE_VERSION_USCITA-0}"
fi
if [ "$TUMAS_WINE_INTERROTTO" = 1 ]; then
    kill -TERM "$$"
fi
exit "${TUMAS_WINE_USCITA-0}"
"#;

const INFO_BOTTLES_UTENTE: &[&str] = &["info", "--user", BOTTLES];
const INFO_BOTTLES_SISTEMA: &[&str] = &["info", "--system", BOTTLES];
const BOTTLES_ASSENTE: &[&[&str]] = &[INFO_BOTTLES_UTENTE, INFO_BOTTLES_SISTEMA];
const INFO_STATO: &[&[&str]] = &[
    INFO_BOTTLES_UTENTE,
    &["info", "--user", STEAM],
    &["info", "--system", STEAM],
    &["info", "--user", HEROIC],
    &["info", "--system", HEROIC],
];

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-compat-{}-{nome}", process::id()));
        fs::create_dir(&cartella).unwrap();
        let prova = Self(cartella);
        for (nome, contenuto) in [("flatpak", FLATPAK), ("wine", WINE)] {
            let file = prova.0.join(nome);
            fs::write(&file, contenuto).unwrap();
            fs::set_permissions(file, fs::Permissions::from_mode(0o700)).unwrap();
        }
        for nome in [
            "programma.exe",
            "pacchetto.msi",
            "documento.txt",
            "programma con spazi.exe",
        ] {
            fs::write(prova.0.join(nome), "").unwrap();
        }
        fs::create_dir(prova.0.join("cartella.exe")).unwrap();
        prova
    }

    fn registro(&self, programma: &str) -> PathBuf {
        self.0.join(format!("argomenti-{programma}"))
    }

    fn file_programmi(&self) -> PathBuf {
        self.0.join("usr/share/tumas/compat/programmi.toml")
    }

    fn copia_programmi(&self) {
        let file = self.file_programmi();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let sorgente = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dati/compat/programmi.toml");
        fs::copy(sorgente, file).unwrap();
    }

    fn scrivi_programmi(&self, contenuto: &str) {
        let file = self.file_programmi();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contenuto).unwrap();
    }

    fn comando(&self, argomenti: &[&str]) -> Command {
        let registro_flatpak = self.registro("flatpak");
        let registro_wine = self.registro("wine");
        for registro in [&registro_flatpak, &registro_wine] {
            if let Err(errore) = fs::remove_file(registro) {
                assert_eq!(errore.kind(), io::ErrorKind::NotFound);
            }
        }

        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .current_dir(&self.0)
            .arg("compat")
            .args(argomenti)
            .env("TUMAS_FLATPAK", self.0.join("flatpak"))
            .env("TUMAS_WINE", self.0.join("wine"))
            .env("TUMAS_RADICE", &self.0)
            .env("TUMAS_ARGOMENTI_FLATPAK", registro_flatpak)
            .env("TUMAS_ARGOMENTI_WINE", registro_wine)
            .env("TUMAS_FLATPAK_UTENTE", "")
            .env("TUMAS_FLATPAK_SISTEMA", "");
        for variabile in [
            "TUMAS_FLATPAK_USCITA",
            "TUMAS_FLATPAK_INTERROTTO",
            "TUMAS_WINE_VERSION",
            "TUMAS_WINE_VERSION_USCITA",
            "TUMAS_WINE_USCITA",
            "TUMAS_WINE_INTERROTTO",
        ] {
            comando.env_remove(variabile);
        }
        comando
    }

    fn esegui(&self, argomenti: &[&str]) -> Output {
        self.comando(argomenti).output().unwrap()
    }

    fn verifica_chiamate(&self, flatpak: &[&[&str]], wine: &[&[&str]]) {
        for (programma, attese) in [("flatpak", flatpak), ("wine", wine)] {
            let registro = self.registro(programma);
            if attese.is_empty() {
                assert!(!registro.exists(), "Registro inatteso per {programma}");
            } else {
                let contenuto = fs::read_to_string(registro).unwrap();
                let chiamate: Vec<Vec<&str>> = contenuto
                    .strip_prefix("---\n")
                    .unwrap()
                    .split("\n---\n")
                    .map(|blocco| blocco.lines().collect())
                    .collect();
                assert_eq!(chiamate, attese, "{programma}");
            }
        }
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn verifica_successo(output: Output, stdout: &str) {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, stdout.as_bytes());
    assert!(output.stderr.is_empty(), "{output:?}");
}

fn verifica_errore(output: &Output, stdout: &str, stderr: &str) {
    assert!(!output.status.success(), "{output:?}");
    assert_eq!(output.stdout, stdout.as_bytes());
    assert_eq!(output.stderr, stderr.as_bytes());
}

#[test]
fn mostra_lista_in_testo() {
    let prova = Prova::nuova("lista-testo");
    prova.copia_programmi();
    let atteso = "\
Adobe Creative Cloud
  Stato: non funziona
  Via: nessuna
  Nota: limite dichiarato di Tumas Compat
  ProtonDB: https://www.protondb.com/search?q=Adobe%20Creative%20Cloud

Microsoft Office recente
  Stato: non funziona
  Via: nessuna
  Nota: usare la versione web o una macchina virtuale Windows
  ProtonDB: https://www.protondb.com/search?q=Microsoft%20Office%20recente

giochi con anti-cheat a livello di kernel
  Stato: non funziona
  Via: nessuna
  ProtonDB: https://www.protondb.com/search?q=giochi%20con%20anti-cheat%20a%20livello%20di%20kernel

driver per Windows
  Stato: non funziona
  Via: nessuna
  ProtonDB: https://www.protondb.com/search?q=driver%20per%20Windows

alcuni sistemi anticopia
  Stato: parziale
  Via: nessuna
  Nota: dipende dal sistema
  ProtonDB: https://www.protondb.com/search?q=alcuni%20sistemi%20anticopia
";
    for argomenti in [&["lista"][..], &["lista", ""][..]] {
        verifica_successo(prova.esegui(argomenti), atteso);
        prova.verifica_chiamate(&[], &[]);
    }
}

#[test]
fn filtra_lista_per_nome() {
    let prova = Prova::nuova("lista-filtro");
    prova.copia_programmi();
    for filtro in ["office", "OFFICE"] {
        verifica_successo(
            prova.esegui(&["lista", filtro]),
            "\
Microsoft Office recente
  Stato: non funziona
  Via: nessuna
  Nota: usare la versione web o una macchina virtuale Windows
  ProtonDB: https://www.protondb.com/search?q=Microsoft%20Office%20recente
",
        );
    }
    verifica_successo(prova.esegui(&["lista", "assente"]), "");
    verifica_successo(prova.esegui(&["lista", "assente", "--json"]), "[]\n");
}

#[test]
fn mostra_lista_in_json() {
    let prova = Prova::nuova("lista-json");
    prova.copia_programmi();
    verifica_successo(
        prova.esegui(&["lista", "--json"]),
        r#"[
  {
    "nome": "Adobe Creative Cloud",
    "stato": "non funziona",
    "via": "nessuna",
    "nota": "limite dichiarato di Tumas Compat",
    "protondb": "https://www.protondb.com/search?q=Adobe%20Creative%20Cloud"
  },
  {
    "nome": "Microsoft Office recente",
    "stato": "non funziona",
    "via": "nessuna",
    "nota": "usare la versione web o una macchina virtuale Windows",
    "protondb": "https://www.protondb.com/search?q=Microsoft%20Office%20recente"
  },
  {
    "nome": "giochi con anti-cheat a livello di kernel",
    "stato": "non funziona",
    "via": "nessuna",
    "nota": null,
    "protondb": "https://www.protondb.com/search?q=giochi%20con%20anti-cheat%20a%20livello%20di%20kernel"
  },
  {
    "nome": "driver per Windows",
    "stato": "non funziona",
    "via": "nessuna",
    "nota": null,
    "protondb": "https://www.protondb.com/search?q=driver%20per%20Windows"
  },
  {
    "nome": "alcuni sistemi anticopia",
    "stato": "parziale",
    "via": "nessuna",
    "nota": "dipende dal sistema",
    "protondb": "https://www.protondb.com/search?q=alcuni%20sistemi%20anticopia"
  }
]
"#,
    );
    prova.verifica_chiamate(&[], &[]);
}

#[test]
fn filtra_lista_in_json_con_opzione_prima_o_dopo() {
    let prova = Prova::nuova("lista-filtro-json");
    prova.copia_programmi();
    for argomenti in [["lista", "office", "--json"], ["lista", "--json", "office"]] {
        verifica_successo(
            prova.esegui(&argomenti),
            r#"[
  {
    "nome": "Microsoft Office recente",
    "stato": "non funziona",
    "via": "nessuna",
    "nota": "usare la versione web o una macchina virtuale Windows",
    "protondb": "https://www.protondb.com/search?q=Microsoft%20Office%20recente"
  }
]
"#,
        );
    }
}

#[test]
fn codifica_il_nome_per_protondb_e_omette_le_note_vuote() {
    let prova = Prova::nuova("lista-protondb");
    for nota in ["", "   "] {
        prova.scrivi_programmi(&format!(
            "[[programmi]]\nnome = 'Prova & Città'\nstato = 'funziona'\nvia = 'wine'\nnota = '{nota}'\n"
        ));
        verifica_successo(
            prova.esegui(&["lista", "CITTÀ"]),
            "Prova & Città\n  Stato: funziona\n  Via: wine\n  ProtonDB: https://www.protondb.com/search?q=Prova%20%26%20Citt%C3%A0\n",
        );
        verifica_successo(
            prova.esegui(&["lista", "--json"]),
            r#"[
  {
    "nome": "Prova & Città",
    "stato": "funziona",
    "via": "wine",
    "nota": null,
    "protondb": "https://www.protondb.com/search?q=Prova%20%26%20Citt%C3%A0"
  }
]
"#,
        );
    }
}

#[test]
fn segnala_file_dei_programmi_mancante() {
    let prova = Prova::nuova("lista-file-mancante");
    verifica_errore(
        &prova.esegui(&["lista"]),
        "",
        &format!(
            "File dei programmi non trovato: {}.\n",
            prova.file_programmi().display()
        ),
    );
}

#[test]
fn segnala_file_dei_programmi_illeggibile() {
    let prova = Prova::nuova("lista-file-illeggibile");
    fs::create_dir_all(prova.file_programmi()).unwrap();
    let output = prova.esegui(&["lista"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let errore = String::from_utf8(output.stderr).unwrap();
    assert!(errore.starts_with(&format!(
        "Impossibile leggere il file dei programmi «{}»: ",
        prova.file_programmi().display()
    )));
}

#[test]
fn segnala_toml_non_valido() {
    let prova = Prova::nuova("lista-toml-non-valido");
    prova.scrivi_programmi("[[programmi]");
    let output = prova.esegui(&["lista"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let errore = String::from_utf8(output.stderr).unwrap();
    assert!(errore.starts_with(&format!(
        "File dei programmi non valido: {}: ",
        prova.file_programmi().display()
    )));
}

#[test]
fn segnala_voci_non_valide_anche_se_escluse_dal_filtro() {
    let prova = Prova::nuova("lista-voci-non-valide");
    for (nome, stato, via, errore) in [
        (
            "Prova",
            "forse",
            "wine",
            "stato sconosciuto «forse» per «Prova».",
        ),
        (
            "Prova",
            "parziale",
            "flatpak",
            "via sconosciuta «flatpak» per «Prova».",
        ),
        ("   ", "funziona", "wine", "nome vuoto."),
    ] {
        prova.scrivi_programmi(&format!(
            "[[programmi]]\nnome = '{nome}'\nstato = '{stato}'\nvia = '{via}'\n"
        ));
        verifica_errore(
            &prova.esegui(&["lista", "assente"]),
            "",
            &format!(
                "File dei programmi non valido: {}: {errore}\n",
                prova.file_programmi().display()
            ),
        );
    }
}

#[test]
fn mostra_lista_vuota() {
    let prova = Prova::nuova("lista-vuota");
    prova.scrivi_programmi("programmi = []\n");
    verifica_successo(prova.esegui(&["lista"]), "");
    verifica_successo(prova.esegui(&["lista", "--json"]), "[]\n");
}

#[test]
fn avvia_exe_con_bottles_utente() {
    let prova = Prova::nuova("bottles-utente");
    let output = prova
        .comando(&["run", "programma.exe"])
        .env("TUMAS_FLATPAK_UTENTE", format!("{STEAM}\n{BOTTLES}"))
        .output()
        .unwrap();
    verifica_successo(output, "");
    prova.verifica_chiamate(
        &[INFO_BOTTLES_UTENTE, &["run", BOTTLES, "programma.exe"]],
        &[],
    );
}

#[test]
fn avvia_msi_con_bottles_sistema() {
    let prova = Prova::nuova("bottles-sistema");
    let output = prova
        .comando(&["run", "pacchetto.msi"])
        .env("TUMAS_FLATPAK_SISTEMA", BOTTLES)
        .output()
        .unwrap();
    verifica_successo(output, "");
    prova.verifica_chiamate(
        &[
            INFO_BOTTLES_UTENTE,
            INFO_BOTTLES_SISTEMA,
            &["run", BOTTLES, "pacchetto.msi"],
        ],
        &[],
    );
}

#[test]
fn inoltra_argomenti_separati_a_wine() {
    let prova = Prova::nuova("wine-exe");
    for argomento in ["-argomento", "-h", "--help", "--"] {
        let output = prova.esegui(&["run", "programma.exe", argomento, "due parole"]);
        verifica_successo(output, SUGGERIMENTO);
        prova.verifica_chiamate(
            BOTTLES_ASSENTE,
            &[&["programma.exe", argomento, "due parole"]],
        );
    }
}

#[test]
fn avvia_msi_con_msiexec() {
    let prova = Prova::nuova("wine-msi");
    let output = prova.esegui(&["run", "pacchetto.msi"]);
    verifica_successo(output, SUGGERIMENTO);
    prova.verifica_chiamate(BOTTLES_ASSENTE, &[&["msiexec", "/i", "pacchetto.msi"]]);
}

#[test]
fn segnala_wine_assente_senza_bottles() {
    let prova = Prova::nuova("wine-assente");
    let output = prova
        .comando(&["run", "programma.exe"])
        .env("TUMAS_WINE", prova.0.join("assente"))
        .output()
        .unwrap();
    verifica_errore(
        &output,
        SUGGERIMENTO,
        "Bottles non è installato e Wine non è disponibile.\n",
    );
    prova.verifica_chiamate(BOTTLES_ASSENTE, &[]);
}

#[test]
fn usa_wine_senza_flatpak() {
    let prova = Prova::nuova("senza-flatpak");
    let output = prova
        .comando(&["run", "programma.exe"])
        .env("TUMAS_FLATPAK", prova.0.join("assente"))
        .output()
        .unwrap();
    verifica_successo(output, SUGGERIMENTO);
    prova.verifica_chiamate(&[], &[&["programma.exe"]]);
}

#[test]
fn rifiuta_file_non_validi_prima_di_chiamare_programmi() {
    let prova = Prova::nuova("file-non-validi");
    for (file, errore) in [
        (
            "documento.txt",
            "Estensione non valida: documento.txt. Sono ammessi solo i file .exe e .msi.\n",
        ),
        ("mancante.exe", "File non trovato: mancante.exe.\n"),
        ("cartella.exe", "Non è un file: cartella.exe.\n"),
    ] {
        verifica_errore(&prova.esegui(&["run", file]), "", errore);
        prova.verifica_chiamate(&[], &[]);
    }
}

#[test]
fn accetta_estensione_maiuscola_e_percorso_con_spazi() {
    let prova = Prova::nuova("maiuscole-spazi");
    fs::write(prova.0.join("PROGRAMMA.EXE"), "").unwrap();
    for file in ["PROGRAMMA.EXE", "programma con spazi.exe"] {
        verifica_successo(prova.esegui(&["run", file]), SUGGERIMENTO);
        prova.verifica_chiamate(BOTTLES_ASSENTE, &[&[file]]);
    }
}

#[test]
fn rifiuta_argomenti_aggiuntivi_con_bottles() {
    let prova = Prova::nuova("argomenti-bottles");
    let output = prova
        .comando(&["run", "programma.exe", "-argomento"])
        .env("TUMAS_FLATPAK_UTENTE", BOTTLES)
        .output()
        .unwrap();
    verifica_errore(&output, "", ERRORE_ARGOMENTI);
    prova.verifica_chiamate(&[INFO_BOTTLES_UTENTE], &[]);
}

#[test]
fn rifiuta_argomenti_aggiuntivi_msi_prima_di_cercare_bottles() {
    let prova = Prova::nuova("argomenti-msi");
    let output = prova.esegui(&["run", "pacchetto.msi", "argomento"]);
    verifica_errore(&output, "", ERRORE_ARGOMENTI);
    prova.verifica_chiamate(&[], &[]);
}

#[test]
fn propaga_il_codice_di_uscita_di_wine() {
    let prova = Prova::nuova("uscita-wine");
    let output = prova
        .comando(&["run", "programma.exe"])
        .env("TUMAS_WINE_USCITA", "42")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(42));
    verifica_errore(
        &output,
        SUGGERIMENTO,
        "Esecuzione non riuscita: wine è uscito con codice 42.\n",
    );
}

#[test]
fn propaga_il_codice_di_uscita_di_flatpak() {
    let prova = Prova::nuova("uscita-flatpak");
    let output = prova
        .comando(&["run", "programma.exe"])
        .env("TUMAS_FLATPAK_UTENTE", BOTTLES)
        .env("TUMAS_FLATPAK_USCITA", "43")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(43));
    verifica_errore(
        &output,
        "",
        "Esecuzione non riuscita: flatpak è uscito con codice 43.\n",
    );
}

#[test]
fn segnala_wine_interrotto() {
    let prova = Prova::nuova("wine-interrotto");
    let output = prova
        .comando(&["run", "programma.exe"])
        .env("TUMAS_WINE_INTERROTTO", "1")
        .output()
        .unwrap();
    assert!(output.status.code().is_some());
    verifica_errore(
        &output,
        SUGGERIMENTO,
        "Esecuzione non riuscita: wine è stato interrotto.\n",
    );
}

#[test]
fn mostra_stato_in_testo_e_json() {
    let prova = Prova::nuova("stato");
    for (argomenti, atteso) in [
        (
            &["stato"][..],
            "Wine di sistema: wine-11.0\nBottles: installato\nSteam: installato\nHeroic: non installato\n\
             NTSYNC: non attivo\nDXVK: non installato\nGameMode: non attivo\n",
        ),
        (
            &["stato", "--json"][..],
            "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": true,\n  \"steam\": true,\n  \"heroic\": false,\n  \
             \"ntsync\": false,\n  \"dxvk\": false,\n  \"gamemode\": false\n}\n",
        ),
    ] {
        let output = prova
            .comando(argomenti)
            .env("TUMAS_FLATPAK_UTENTE", BOTTLES)
            .env("TUMAS_FLATPAK_SISTEMA", STEAM)
            .env("TUMAS_WINE_VERSION", "wine-11.0   ")
            .output()
            .unwrap();
        verifica_successo(output, atteso);
        prova.verifica_chiamate(INFO_STATO, &[&["--version"]]);
    }
}

#[test]
fn mostra_stato_senza_wine() {
    let prova = Prova::nuova("stato-senza-wine");
    for (argomenti, atteso) in [
        (
            &["stato"][..],
            "Wine di sistema: non installato\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
             NTSYNC: non attivo\nDXVK: non installato\nGameMode: non attivo\n",
        ),
        (
            &["stato", "--json"][..],
            "{\n  \"wine\": null,\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
             \"ntsync\": false,\n  \"dxvk\": false,\n  \"gamemode\": false\n}\n",
        ),
    ] {
        let output = prova
            .comando(argomenti)
            .env("TUMAS_WINE", prova.0.join("assente"))
            .output()
            .unwrap();
        verifica_successo(output, atteso);
        assert!(!prova.registro("wine").exists());
    }
}

#[test]
fn mostra_stato_senza_flatpak() {
    let prova = Prova::nuova("stato-senza-flatpak");
    for (argomenti, atteso) in [
        (
            &["stato"][..],
            "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
             NTSYNC: non attivo\nDXVK: non installato\nGameMode: non attivo\n",
        ),
        (
            &["stato", "--json"][..],
            "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
             \"ntsync\": false,\n  \"dxvk\": false,\n  \"gamemode\": false\n}\n",
        ),
    ] {
        let output = prova
            .comando(argomenti)
            .env("TUMAS_FLATPAK", prova.0.join("assente"))
            .output()
            .unwrap();
        verifica_successo(output, atteso);
        prova.verifica_chiamate(&[], &[&["--version"]]);
    }
}

#[test]
fn mostra_stato_con_ntsync_dxvk_e_gamemode() {
    let prova = Prova::nuova("stato-componenti-presenti");
    for percorso in [
        "dev/ntsync",
        "usr/lib64/wine-wow64/wine/x86_64-windows/dxvk-d3d11.dll",
        "usr/bin/gamemoded",
    ] {
        let file = prova.0.join(percorso);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }

    verifica_successo(
        prova.esegui(&["stato"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: attivo\nDXVK: installato\nGameMode: attivo\n",
    );
    verifica_successo(
        prova.esegui(&["stato", "--json"]),
        "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
         \"ntsync\": true,\n  \"dxvk\": true,\n  \"gamemode\": true\n}\n",
    );
}

#[test]
fn mostra_stato_con_solo_ntsync() {
    let prova = Prova::nuova("stato-solo-ntsync");
    fs::create_dir(prova.0.join("dev")).unwrap();
    fs::write(prova.0.join("dev/ntsync"), "").unwrap();

    verifica_successo(
        prova.esegui(&["stato"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: attivo\nDXVK: non installato\nGameMode: non attivo\n",
    );
}

#[test]
fn segnala_errore_della_versione_di_wine() {
    let prova = Prova::nuova("stato-errore-wine");
    let output = prova
        .comando(&["stato"])
        .env("TUMAS_WINE_VERSION_USCITA", "1")
        .output()
        .unwrap();
    verifica_errore(
        &output,
        "",
        "Impossibile leggere la versione di Wine: wine è uscito con codice 1.\n",
    );
    prova.verifica_chiamate(&[], &[&["--version"]]);
}

#[test]
fn mostra_uso_senza_file() {
    let prova = Prova::nuova("senza-file");
    verifica_errore(
        &prova.esegui(&["run"]),
        "",
        "Uso: tumas compat run FILE [ARGOMENTI...]\n",
    );
    prova.verifica_chiamate(&[], &[]);
}
