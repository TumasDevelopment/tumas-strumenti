#![cfg(unix)]

mod comune;

use std::{
    env, fs, io,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{self, Command, Output},
};

use serde_json::{Value, json};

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

const LSBLK: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    printf '%s\n' "$@"
} >> "$TUMAS_ARGOMENTI_LSBLK"

if [ -n "$TUMAS_LSBLK_USCITA" ]; then
    exit "$TUMAS_LSBLK_USCITA"
fi
cat "$TUMAS_LSBLK_FILE"
"#;

const TIMEDATECTL: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    printf '%s\n' "$@"
} >> "$TUMAS_ARGOMENTI_TIMEDATECTL"

if [ -n "$TUMAS_TIMEDATECTL_USCITA" ]; then
    exit "$TUMAS_TIMEDATECTL_USCITA"
fi
printf '%s\n' "${TUMAS_TIMEDATECTL_VALORE-yes}"
"#;

const DF: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    printf '%s\n' "$@"
} >> "$TUMAS_ARGOMENTI_DF"
if [ -n "$TUMAS_DF_USCITA" ]; then
    exit "$TUMAS_DF_USCITA"
fi
printf 'Avail\n  %s  \n\n' "${TUMAS_DF_DISPONIBILI:-1000000000}"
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
        for (nome, contenuto) in [
            ("flatpak", FLATPAK),
            ("wine", WINE),
            ("lsblk", LSBLK),
            ("timedatectl", TIMEDATECTL),
            ("df", DF),
        ] {
            let file = prova.0.join(nome);
            comune::crea_programma(&file, contenuto);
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

    fn scrivi_dischi(&self, contenuto: &str) {
        fs::write(self.0.join("dischi.json"), contenuto).unwrap();
    }

    fn comando(&self, argomenti: &[&str]) -> Command {
        let registro_flatpak = self.registro("flatpak");
        let registro_wine = self.registro("wine");
        let registro_lsblk = self.registro("lsblk");
        let registro_timedatectl = self.registro("timedatectl");
        let registro_df = self.registro("df");
        for registro in [
            &registro_flatpak,
            &registro_wine,
            &registro_lsblk,
            &registro_timedatectl,
            &registro_df,
        ] {
            if let Err(errore) = fs::remove_file(registro) {
                assert_eq!(errore.kind(), io::ErrorKind::NotFound);
            }
        }

        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .current_dir(&self.0)
            .arg("compat")
            .args(argomenti)
            .env("TUMAS_LINGUA", "it")
            .env("TUMAS_FLATPAK", self.0.join("flatpak"))
            .env("TUMAS_WINE", self.0.join("wine"))
            .env("TUMAS_LSBLK", self.0.join("lsblk"))
            .env("TUMAS_TIMEDATECTL", self.0.join("timedatectl"))
            .env("TUMAS_DF", self.0.join("df"))
            .env("TUMAS_RADICE", &self.0)
            .env("TUMAS_ARGOMENTI_FLATPAK", registro_flatpak)
            .env("TUMAS_ARGOMENTI_WINE", registro_wine)
            .env("TUMAS_ARGOMENTI_LSBLK", registro_lsblk)
            .env("TUMAS_ARGOMENTI_TIMEDATECTL", registro_timedatectl)
            .env("TUMAS_ARGOMENTI_DF", registro_df)
            .env("TUMAS_DF_DISPONIBILI", "1000000000")
            .env("TUMAS_LSBLK_FILE", self.0.join("dischi.json"))
            .env("TUMAS_TIMEDATECTL_VALORE", "yes")
            .env("TUMAS_FLATPAK_UTENTE", "")
            .env("TUMAS_FLATPAK_SISTEMA", "");
        for variabile in [
            "TUMAS_FLATPAK_USCITA",
            "TUMAS_FLATPAK_INTERROTTO",
            "TUMAS_WINE_VERSION",
            "TUMAS_WINE_VERSION_USCITA",
            "TUMAS_WINE_USCITA",
            "TUMAS_WINE_INTERROTTO",
            "TUMAS_LSBLK_USCITA",
            "TUMAS_TIMEDATECTL_USCITA",
            "TUMAS_DF_USCITA",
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

    fn verifica_chiamate_dualboot(&self, lsblk: bool, timedatectl: bool) {
        for (programma, chiamato, atteso) in [
            (
                "lsblk",
                lsblk,
                "---\n-J\n-b\n-o\nNAME,PATH,SIZE,FSTYPE,PARTTYPE,LABEL,MOUNTPOINTS\n",
            ),
            (
                "timedatectl",
                timedatectl,
                "---\nshow\n-p\nLocalRTC\n--value\n",
            ),
        ] {
            let registro = self.registro(programma);
            if chiamato {
                assert_eq!(fs::read_to_string(registro).unwrap(), atteso, "{programma}");
            } else {
                assert!(!registro.exists(), "Registro inatteso per {programma}");
            }
        }
        self.verifica_chiamate(&[], &[]);
    }

    fn esegui_dualboot(&self, json: bool, variabili: &[(&str, &str)]) -> Output {
        let mut comando = self.comando(&["dualboot"]);
        if json {
            comando.arg("--json");
        }
        let output = comando.envs(variabili.iter().copied()).output().unwrap();
        self.verifica_chiamate_dualboot(true, true);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        output
    }

    fn scrivi_cpuinfo(&self, contenuto: &str) {
        fs::create_dir_all(self.0.join("proc")).unwrap();
        fs::write(self.0.join("proc/cpuinfo"), contenuto).unwrap();
    }

    fn scrivi_meminfo(&self, contenuto: &str) {
        fs::create_dir_all(self.0.join("proc")).unwrap();
        fs::write(self.0.join("proc/meminfo"), contenuto).unwrap();
    }

    fn imposta_kvm(&self, presente: bool) {
        let kvm = self.0.join("dev/kvm");
        if presente {
            fs::create_dir_all(self.0.join("dev")).unwrap();
            fs::write(kvm, "").unwrap();
        } else if let Err(errore) = fs::remove_file(kvm) {
            assert_eq!(errore.kind(), io::ErrorKind::NotFound);
        }
    }

    fn prepara_programmi(&self, cartella: &str, nomi: &[&str]) -> PathBuf {
        let bin = self.0.join(cartella);
        fs::create_dir_all(&bin).unwrap();
        for nome in nomi {
            let file = bin.join(nome);
            comune::crea_programma(&file, "#!/bin/sh\nexit 0\n");
        }
        bin
    }

    fn prepara_vm(&self) -> PathBuf {
        self.scrivi_cpuinfo("processor: 0\nflags   : fpu vmx mmx\n");
        self.scrivi_meminfo("MemTotal: 33554432 kB\nMemFree: 4194304 kB\n");
        self.imposta_kvm(true);
        self.prepara_programmi("bin-tutto", PROGRAMMI_VM)
    }

    fn comando_vm(&self, json: bool, bin: &Path) -> Command {
        let mut comando = self.comando(&["vm"]);
        comando.env("HOME", &self.0).env("PATH", bin);
        if json {
            comando.arg("--json");
        }
        comando
    }

    fn esegui_vm(&self, json: bool, bin: &Path, variabili: &[(&str, &str)]) -> Output {
        let mut comando = self.comando_vm(json, bin);
        let output = comando.envs(variabili.iter().copied()).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        self.verifica_chiamate_dualboot(false, false);
        output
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

Notepad++
  Stato: funziona
  Via: wine
  Nota: provata la versione 8.9.9.1 a 64 bit; per aggiornarlo scaricare il nuovo installatore, l'aggiornamento interno non funziona
  ProtonDB: https://www.protondb.com/search?q=Notepad%2B%2B
";
    for argomenti in [&["list"][..], &["list", ""][..]] {
        verifica_successo(prova.esegui(argomenti), atteso);
        prova.verifica_chiamate(&[], &[]);
    }
}

#[test]
fn mostra_lista_in_inglese_con_i_dati_originali() {
    let prova = Prova::nuova("lista-inglese");
    let mut programmi = String::new();
    let mut atteso = Vec::new();
    for (nome, stato, via, stato_inglese, via_inglese) in [
        ("Uno", "non funziona", "nessuna", "does not work", "none"),
        ("Due", "funziona", "bottles", "works", "Bottles"),
        ("Tre", "parziale", "steam", "partial", "Steam"),
        ("Quattro", "funziona", "heroic", "works", "Heroic"),
        ("Cinque", "parziale", "wine", "partial", "Wine"),
    ] {
        programmi.push_str(&format!(
            "[[programmi]]\nnome = '{nome}'\nstato = '{stato}'\nvia = '{via}'\nnota = 'Nota originale'\n"
        ));
        atteso.push(format!(
            "{nome}\n  Status: {stato_inglese}\n  Via: {via_inglese}\n  Note: Nota originale\n  ProtonDB: https://www.protondb.com/search?q={nome}\n"
        ));
    }
    prova.scrivi_programmi(&programmi);
    let output = prova
        .comando(&["list"])
        .env("TUMAS_LINGUA", "en")
        .output()
        .unwrap();
    verifica_successo(output, &atteso.join("\n"));
    prova.verifica_chiamate(&[], &[]);
}

#[test]
fn segnala_in_inglese_il_file_dei_programmi_mancante() {
    let prova = Prova::nuova("lista-file-mancante-inglese");
    let output = prova
        .comando(&["list"])
        .env("TUMAS_LINGUA", "en")
        .output()
        .unwrap();
    verifica_errore(
        &output,
        "",
        &format!(
            "Programs file not found: {}.\n",
            prova.file_programmi().display()
        ),
    );
}

#[test]
fn filtra_lista_per_nome() {
    let prova = Prova::nuova("lista-filtro");
    prova.copia_programmi();
    for filtro in ["office", "OFFICE"] {
        verifica_successo(
            prova.esegui(&["list", filtro]),
            "\
Microsoft Office recente
  Stato: non funziona
  Via: nessuna
  Nota: usare la versione web o una macchina virtuale Windows
  ProtonDB: https://www.protondb.com/search?q=Microsoft%20Office%20recente
",
        );
    }
    verifica_successo(prova.esegui(&["list", "assente"]), "");
    verifica_successo(prova.esegui(&["list", "assente", "--json"]), "[]\n");
}

#[test]
fn mostra_lista_in_json() {
    let prova = Prova::nuova("lista-json");
    prova.copia_programmi();
    verifica_successo(
        prova.esegui(&["list", "--json"]),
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
  },
  {
    "nome": "Notepad++",
    "stato": "funziona",
    "via": "wine",
    "nota": "provata la versione 8.9.9.1 a 64 bit; per aggiornarlo scaricare il nuovo installatore, l'aggiornamento interno non funziona",
    "protondb": "https://www.protondb.com/search?q=Notepad%2B%2B"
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
    for argomenti in [["list", "office", "--json"], ["list", "--json", "office"]] {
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
            prova.esegui(&["list", "CITTÀ"]),
            "Prova & Città\n  Stato: funziona\n  Via: wine\n  ProtonDB: https://www.protondb.com/search?q=Prova%20%26%20Citt%C3%A0\n",
        );
        verifica_successo(
            prova.esegui(&["list", "--json"]),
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
        &prova.esegui(&["list"]),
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
    let output = prova.esegui(&["list"]);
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
    let output = prova.esegui(&["list"]);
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
            &prova.esegui(&["list", "assente"]),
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
    verifica_successo(prova.esegui(&["list"]), "");
    verifica_successo(prova.esegui(&["list", "--json"]), "[]\n");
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
fn segnala_in_inglese_estensione_non_valida() {
    let prova = Prova::nuova("estensione-non-valida-inglese");
    let output = prova
        .comando(&["run", "documento.txt"])
        .env("TUMAS_LINGUA", "en")
        .output()
        .unwrap();
    verifica_errore(
        &output,
        "",
        "Invalid extension: documento.txt. Only .exe and .msi files are allowed.\n",
    );
    prova.verifica_chiamate(&[], &[]);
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
            &["status"][..],
            "Wine di sistema: wine-11.0\nBottles: installato\nSteam: installato\nHeroic: non installato\n\
             NTSYNC: non attivo\nDXVK: non attivo\nVKD3D-Proton: non attivo\nGameMode: non attivo\n",
        ),
        (
            &["status", "--json"][..],
            "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": true,\n  \"steam\": true,\n  \"heroic\": false,\n  \
             \"ntsync\": false,\n  \"dxvk\": false,\n  \"vkd3d_proton\": false,\n  \"gamemode\": false\n}\n",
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
fn mostra_stato_in_inglese() {
    let prova = Prova::nuova("stato-inglese");
    fs::create_dir(prova.0.join("dev")).unwrap();
    fs::write(prova.0.join("dev/ntsync"), "").unwrap();
    let output = prova
        .comando(&["status"])
        .env("TUMAS_LINGUA", "en")
        .env("TUMAS_FLATPAK_UTENTE", BOTTLES)
        .env("TUMAS_FLATPAK_SISTEMA", STEAM)
        .output()
        .unwrap();
    verifica_successo(
        output,
        "System Wine: wine-11.0\nBottles: installed\nSteam: installed\nHeroic: not installed\n\
         NTSYNC: active\nDXVK: not active\nVKD3D-Proton: not active\nGameMode: not active\n",
    );
    prova.verifica_chiamate(INFO_STATO, &[&["--version"]]);
}

#[test]
fn mostra_stato_senza_wine() {
    let prova = Prova::nuova("stato-senza-wine");
    for (argomenti, atteso) in [
        (
            &["status"][..],
            "Wine di sistema: non installato\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
             NTSYNC: non attivo\nDXVK: non attivo\nVKD3D-Proton: non attivo\nGameMode: non attivo\n",
        ),
        (
            &["status", "--json"][..],
            "{\n  \"wine\": null,\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
             \"ntsync\": false,\n  \"dxvk\": false,\n  \"vkd3d_proton\": false,\n  \"gamemode\": false\n}\n",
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
            &["status"][..],
            "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
             NTSYNC: non attivo\nDXVK: non attivo\nVKD3D-Proton: non attivo\nGameMode: non attivo\n",
        ),
        (
            &["status", "--json"][..],
            "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
             \"ntsync\": false,\n  \"dxvk\": false,\n  \"vkd3d_proton\": false,\n  \"gamemode\": false\n}\n",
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
    for percorso in ["dev/ntsync", "usr/bin/gamemoded"] {
        let file = prova.0.join(percorso);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    crea_dll_dxvk(&prova, DXVK_DLL);
    crea_collegamento(&prova, DXVK, DXVK_DLL);

    verifica_successo(
        prova.esegui(&["status"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: attivo\nDXVK: attivo\nVKD3D-Proton: non attivo\nGameMode: attivo\n",
    );
    verifica_successo(
        prova.esegui(&["status", "--json"]),
        "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
         \"ntsync\": true,\n  \"dxvk\": true,\n  \"vkd3d_proton\": false,\n  \"gamemode\": true\n}\n",
    );
}

#[test]
fn mostra_stato_con_solo_ntsync() {
    let prova = Prova::nuova("stato-solo-ntsync");
    fs::create_dir(prova.0.join("dev")).unwrap();
    fs::write(prova.0.join("dev/ntsync"), "").unwrap();

    verifica_successo(
        prova.esegui(&["status"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: attivo\nDXVK: non attivo\nVKD3D-Proton: non attivo\nGameMode: non attivo\n",
    );
}

const DXVK: &str = "/etc/alternatives/wine-d3d11(x86-64)";
const DXVK_DLL: &str = "/usr/lib64/wine-wow64/wine/x86_64-windows/dxvk-d3d11.dll";
const VKD3D_PROTON: &str = "/etc/alternatives/wine-d3d12(x86-64)";
const VKD3D_PROTON_DLL: &str = "/usr/lib64/wine-wow64/wine/x86_64-windows/vkd3d-proton-d3d12.dll";

fn crea_file(prova: &Prova, percorso: &str) {
    let file = prova.0.join(percorso.trim_start_matches('/'));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "").unwrap();
}

fn crea_dll_dxvk(prova: &Prova, dll: &str) {
    crea_file(prova, dll);
}

fn crea_collegamento(prova: &Prova, collegamento: &str, destinazione: &str) {
    let collegamento = prova.0.join(collegamento.trim_start_matches('/'));
    fs::create_dir_all(collegamento.parent().unwrap()).unwrap();
    symlink(destinazione, collegamento).unwrap();
}

#[test]
fn mostra_stato_con_dxvk_e_vkd3d_proton_attivi() {
    let prova = Prova::nuova("stato-dxvk-vkd3d-attivi");
    crea_dll_dxvk(&prova, DXVK_DLL);
    crea_dll_dxvk(&prova, VKD3D_PROTON_DLL);
    crea_collegamento(&prova, DXVK, DXVK_DLL);
    crea_collegamento(&prova, VKD3D_PROTON, VKD3D_PROTON_DLL);

    verifica_successo(
        prova.esegui(&["status"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: non attivo\nDXVK: attivo\nVKD3D-Proton: attivo\nGameMode: non attivo\n",
    );
    verifica_successo(
        prova.esegui(&["status", "--json"]),
        "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
         \"ntsync\": false,\n  \"dxvk\": true,\n  \"vkd3d_proton\": true,\n  \"gamemode\": false\n}\n",
    );
}

#[test]
fn mostra_stato_con_solo_dxvk_attivo() {
    let prova = Prova::nuova("stato-solo-dxvk");
    crea_dll_dxvk(&prova, DXVK_DLL);
    crea_collegamento(&prova, DXVK, DXVK_DLL);

    verifica_successo(
        prova.esegui(&["status"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: non attivo\nDXVK: attivo\nVKD3D-Proton: non attivo\nGameMode: non attivo\n",
    );
    verifica_successo(
        prova.esegui(&["status", "--json"]),
        "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
         \"ntsync\": false,\n  \"dxvk\": true,\n  \"vkd3d_proton\": false,\n  \"gamemode\": false\n}\n",
    );
}

#[test]
fn mostra_stato_non_attivo_con_collegamenti_alle_dll_di_wine() {
    let prova = Prova::nuova("stato-dll-wine");
    crea_dll_dxvk(&prova, DXVK_DLL);
    crea_dll_dxvk(&prova, VKD3D_PROTON_DLL);
    crea_file(
        &prova,
        "/usr/lib64/wine-wow64/wine/x86_64-windows/wine-d3d11.dll",
    );
    crea_file(
        &prova,
        "/usr/lib64/wine-wow64/wine/x86_64-windows/wine-d3d12.dll",
    );
    crea_collegamento(
        &prova,
        DXVK,
        "/usr/lib64/wine-wow64/wine/x86_64-windows/wine-d3d11.dll",
    );
    crea_collegamento(
        &prova,
        VKD3D_PROTON,
        "/usr/lib64/wine-wow64/wine/x86_64-windows/wine-d3d12.dll",
    );

    verifica_successo(
        prova.esegui(&["status"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: non attivo\nDXVK: non attivo\nVKD3D-Proton: non attivo\nGameMode: non attivo\n",
    );
    verifica_successo(
        prova.esegui(&["status", "--json"]),
        "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
         \"ntsync\": false,\n  \"dxvk\": false,\n  \"vkd3d_proton\": false,\n  \"gamemode\": false\n}\n",
    );
}

#[test]
fn mostra_stato_non_attivo_con_collegamento_rotto() {
    let prova = Prova::nuova("stato-collegamento-rotto");
    crea_collegamento(&prova, DXVK, DXVK_DLL);

    verifica_successo(
        prova.esegui(&["status"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: non attivo\nDXVK: non attivo\nVKD3D-Proton: non attivo\nGameMode: non attivo\n",
    );
    verifica_successo(
        prova.esegui(&["status", "--json"]),
        "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
         \"ntsync\": false,\n  \"dxvk\": false,\n  \"vkd3d_proton\": false,\n  \"gamemode\": false\n}\n",
    );
}

#[test]
fn mostra_stato_non_attivo_con_file_normale_al_posto_del_collegamento() {
    let prova = Prova::nuova("stato-file-normale");
    crea_dll_dxvk(&prova, DXVK_DLL);
    crea_file(&prova, DXVK);

    verifica_successo(
        prova.esegui(&["status"]),
        "Wine di sistema: wine-11.0\nBottles: non installato\nSteam: non installato\nHeroic: non installato\n\
         NTSYNC: non attivo\nDXVK: non attivo\nVKD3D-Proton: non attivo\nGameMode: non attivo\n",
    );
    verifica_successo(
        prova.esegui(&["status", "--json"]),
        "{\n  \"wine\": \"wine-11.0\",\n  \"bottles\": false,\n  \"steam\": false,\n  \"heroic\": false,\n  \
         \"ntsync\": false,\n  \"dxvk\": false,\n  \"vkd3d_proton\": false,\n  \"gamemode\": false\n}\n",
    );
}

#[test]
fn segnala_errore_della_versione_di_wine() {
    let prova = Prova::nuova("stato-errore-wine");
    let output = prova
        .comando(&["status"])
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
        "Uso: tumas compat run FILE [ARGUMENTS...]\n",
    );
    prova.verifica_chiamate(&[], &[]);
}

const NOTA_BITLOCKER: &str = "Nota: le partizioni BitLocker si sbloccano in Dolphin con la password o la chiave di ripristino.\n";
const CONSIGLIO_OROLOGIO: &str = "Suggerimento: Windows usa l'ora locale; Tumas OS può usare la stessa convenzione con «timedatectl set-local-rtc 1».\n";
const CONSIGLIO_NTFS: &str = "Suggerimento: disattiva l'Avvio rapido di Windows per usare le partizioni NTFS senza rischi.\n";
const DISCHI_SCONOSCIUTI: &str =
    "Windows: sconosciuto\nNTFS: sconosciuto\nBitLocker: sconosciuto\nOrologio: ora locale\n";
const OROLOGIO_SCONOSCIUTO: &str =
    "Windows: rilevato\nNTFS: nessuna\nBitLocker: nessuna\nOrologio: sconosciuto\n";
const DISCO_CON_MSR: &str =
    r#"{"blockdevices":[{"parttype":"e3c9e316-0b5c-4db8-817d-f92df00215ae"}]}"#;
const TIPO_RIPRISTINO: &str = concat!("DE94BBA4-06D1-4D40", "-A16A-BFD50179D6AC");

#[test]
fn mostra_dualboot_in_testo_e_json() {
    let prova = Prova::nuova("dualboot-completo");
    prova.scrivi_dischi(
        r#"{"blockdevices":[{"name":"nvme0n1","children":[
            {"name":"nvme0n1p1","fstype":"vfat","label":"EFI"},
            {"name":"nvme0n1p2","parttype":"e3c9e316-0b5c-4db8-817d-f92df00215ae"},
            {"name":"nvme0n1p3","path":"/dev/nvme0n1p3","fstype":"ntfs","label":"Windows",
             "size":161061273600,"mountpoints":[null,"/run/media/prova/Windows"]},
            {"name":"nvme0n1p4","path":"/dev/nvme0n1p4","fstype":"BitLocker",
             "size":268435456000,"mountpoints":[null]}
        ]}]}"#,
    );
    verifica_successo(
        prova.esegui_dualboot(false, &[]),
        &format!(
            "Windows: rilevato\nNTFS:\n  /dev/nvme0n1p3  «Windows»  150,0 GiB  montata in /run/media/prova/Windows\n\
             BitLocker:\n  /dev/nvme0n1p4  250,0 GiB\nOrologio: ora locale\n{NOTA_BITLOCKER}{CONSIGLIO_NTFS}"
        ),
    );
    verifica_successo(
        prova.esegui_dualboot(true, &[]),
        r#"{
  "windows": true,
  "ntfs": [
    {
      "percorso": "/dev/nvme0n1p3",
      "etichetta": "Windows",
      "dimensione": "150,0 GiB",
      "montaggio": "/run/media/prova/Windows"
    }
  ],
  "bitlocker": [
    {
      "percorso": "/dev/nvme0n1p4",
      "dimensione": "250,0 GiB"
    }
  ],
  "orologio_locale": true
}
"#,
    );
}

#[test]
fn mostra_dualboot_completo_in_inglese() {
    let prova = Prova::nuova("dualboot-completo-en");
    prova.scrivi_dischi(
        r#"{"blockdevices":[
            {"path":"/dev/sda1","fstype":"ntfs","label":"Windows",
             "size":161061273600,"mountpoints":[null,"/run/media/prova/Windows"]},
            {"fstype":"ntfs"},
            {"path":"/dev/sda3","fstype":"BitLocker","size":268435456000}
        ]}"#,
    );
    for (rtc, orologio, consiglio) in [
        ("yes", "local time", ""),
        (
            "no",
            "UTC",
            "Hint: Windows uses local time; Tumas OS can use the same convention with \"timedatectl set-local-rtc 1\".\n",
        ),
    ] {
        verifica_successo(
            prova.esegui_dualboot(
                false,
                &[("TUMAS_LINGUA", "en"), ("TUMAS_TIMEDATECTL_VALORE", rtc)],
            ),
            &format!(
                "Windows: detected\nNTFS:\n  /dev/sda1  «Windows»  150,0 GiB  mounted at /run/media/prova/Windows\n\
                 \x20 unknown  «no label»  unknown  not mounted\n\
                 BitLocker:\n  /dev/sda3  250,0 GiB\nClock: {orologio}\n\
                 Note: BitLocker partitions are unlocked in Dolphin with the password or recovery key.\n\
                 {consiglio}Hint: disable Windows Fast Startup to use NTFS partitions safely.\n"
            ),
        );
    }

    let italiano = prova.esegui_dualboot(true, &[]);
    let inglese = prova.esegui_dualboot(true, &[("TUMAS_LINGUA", "en")]);
    assert_eq!(inglese.stdout, italiano.stdout);
    assert!(inglese.stderr.is_empty(), "{inglese:?}");
}

#[test]
fn mostra_dualboot_senza_indizi_in_inglese() {
    let prova = Prova::nuova("dualboot-nessun-indizio-en");
    prova.scrivi_dischi(r#"{"blockdevices":[{"fstype":"ext4"}]}"#);
    verifica_successo(
        prova.esegui_dualboot(false, &[("TUMAS_LINGUA", "en")]),
        "Windows: not detected\nNTFS: none\nBitLocker: none\nClock: local time\n",
    );
}

#[test]
fn segnala_fallimenti_dualboot_in_inglese() {
    let prova = Prova::nuova("dualboot-comandi-falliti-en");
    let variabili = [
        ("TUMAS_LINGUA", "en"),
        ("TUMAS_LSBLK_USCITA", "1"),
        ("TUMAS_TIMEDATECTL_USCITA", "2"),
    ];
    let avvisi = b"Warning: cannot read the disks: lsblk exited with code 1.\n\
                   Warning: cannot read the clock: timedatectl exited with code 2.\n";
    let output = prova.esegui_dualboot(false, &variabili);
    assert_eq!(
        output.stdout,
        b"Windows: unknown\nNTFS: unknown\nBitLocker: unknown\nClock: unknown\n"
    );
    assert_eq!(output.stderr, avvisi);
    let output = prova.esegui_dualboot(true, &variabili);
    assert_eq!(output.stderr, avvisi);
}

#[test]
fn segnala_risposte_dualboot_non_valide_in_inglese() {
    let prova = Prova::nuova("dualboot-risposte-errate-en");
    prova.scrivi_dischi("non json");
    let output = prova.esegui_dualboot(
        false,
        &[
            ("TUMAS_LINGUA", "en"),
            ("TUMAS_TIMEDATECTL_VALORE", "forse"),
        ],
    );
    let avvisi = String::from_utf8(output.stderr).unwrap();
    assert!(
        avvisi.starts_with("Warning: cannot read the disks: Invalid lsblk output: "),
        "{avvisi}"
    );
    assert!(
        avvisi.ends_with(
            "\nWarning: cannot read the clock: Invalid timedatectl response: \"forse\".\n"
        ),
        "{avvisi}"
    );
}

#[test]
fn segnala_comandi_dualboot_assenti_in_inglese() {
    let prova = Prova::nuova("dualboot-comandi-assenti-en");
    let assente = prova.0.join("assente");
    let output = prova
        .comando(&["dualboot"])
        .env("TUMAS_LINGUA", "en")
        .env("TUMAS_LSBLK", &assente)
        .env("TUMAS_TIMEDATECTL", &assente)
        .output()
        .unwrap();
    prova.verifica_chiamate_dualboot(false, false);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let avvisi = String::from_utf8(output.stderr).unwrap();
    assert!(
        avvisi.starts_with("Warning: cannot read the disks: lsblk is not available: "),
        "{avvisi}"
    );
    assert!(
        avvisi.contains("\nWarning: cannot read the clock: timedatectl is not available: "),
        "{avvisi}"
    );
}

#[test]
fn elenca_solo_la_partizione_ntfs_dati() {
    let prova = Prova::nuova("dualboot-dati-e-ripristino");
    prova.scrivi_dischi(
        &json!({"blockdevices": [{"name": "sda", "children": [
            {"path": "/dev/sda1", "fstype": "ntfs", "label": "Dati", "mountpoints": ["/dati"]},
            {"path": "/dev/sda2", "fstype": "ntfs", "parttype": TIPO_RIPRISTINO,
             "mountpoints": ["/ripristino"]}
        ]}]})
        .to_string(),
    );
    verifica_successo(
        prova.esegui_dualboot(false, &[]),
        &format!(
            "Windows: rilevato\nNTFS:\n  /dev/sda1  «Dati»  sconosciuta  montata in /dati\n\
             BitLocker: nessuna\nOrologio: ora locale\n{CONSIGLIO_NTFS}"
        ),
    );
    let output = prova.esegui_dualboot(true, &[]);
    assert!(output.stderr.is_empty(), "{output:?}");
    let riepilogo: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        riepilogo,
        json!({
            "windows": true,
            "ntfs": [{
                "percorso": "/dev/sda1",
                "etichetta": "Dati",
                "dimensione": "sconosciuta",
                "montaggio": "/dati"
            }],
            "bitlocker": [],
            "orologio_locale": true
        })
    );
}

#[test]
fn rileva_windows_da_solo_ripristino_ntfs_o_bitlocker() {
    let prova = Prova::nuova("dualboot-solo-ripristino");
    for (parttype, montaggio) in [
        (TIPO_RIPRISTINO.to_ascii_lowercase(), None),
        (TIPO_RIPRISTINO.to_owned(), Some("/ripristino")),
    ] {
        for fstype in ["ntfs", "bitlocker"] {
            prova.scrivi_dischi(
                &json!({"blockdevices": [{"name": "sda", "children": [{
                    "path": "/dev/sda1", "fstype": fstype, "parttype": parttype,
                    "mountpoints": [montaggio]
                }]}]})
                .to_string(),
            );
            verifica_successo(
                prova.esegui_dualboot(false, &[]),
                "Windows: rilevato\nNTFS: nessuna\nBitLocker: nessuna\nOrologio: ora locale\n",
            );
            let output = prova.esegui_dualboot(true, &[]);
            assert!(output.stderr.is_empty(), "{output:?}");
            let riepilogo: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                riepilogo,
                json!({"windows": true, "ntfs": [], "bitlocker": [], "orologio_locale": true})
            );
        }
    }
}

#[test]
fn visita_il_figlio_ntfs_del_ripristino() {
    let prova = Prova::nuova("dualboot-figlio-del-ripristino");
    prova.scrivi_dischi(
        &json!({"blockdevices": [{
            "fstype": "ntfs", "parttype": TIPO_RIPRISTINO,
            "children": [{"path": "/dev/sda2", "fstype": "ntfs"}]
        }]})
        .to_string(),
    );
    verifica_successo(
        prova.esegui_dualboot(false, &[]),
        &format!(
            "Windows: rilevato\nNTFS:\n  /dev/sda2  «senza etichetta»  sconosciuta  non montata\n\
             BitLocker: nessuna\nOrologio: ora locale\n{CONSIGLIO_NTFS}"
        ),
    );
}

#[test]
fn non_deduce_windows_da_sola_ntfs() {
    let prova = Prova::nuova("dualboot-solo-ntfs");
    prova.scrivi_dischi(
        r#"{"blockdevices":[{"name":"sda1","fstype":"ntfs","size":1073741824,"mountpoints":[null]}]}"#,
    );
    verifica_successo(
        prova.esegui_dualboot(false, &[("TUMAS_TIMEDATECTL_VALORE", "no")]),
        &format!(
            "Windows: non rilevato\nNTFS:\n  sda1  «senza etichetta»  1,0 GiB  non montata\n\
             BitLocker: nessuna\nOrologio: UTC\n{CONSIGLIO_NTFS}"
        ),
    );
}

#[test]
fn mostra_dualboot_senza_indizi() {
    let prova = Prova::nuova("dualboot-nessun-indizio");
    prova.scrivi_dischi(r#"{"blockdevices":[{"fstype":"ext4"}]}"#);
    verifica_successo(
        prova.esegui_dualboot(false, &[]),
        "Windows: non rilevato\nNTFS: nessuna\nBitLocker: nessuna\nOrologio: ora locale\n",
    );
}

#[test]
fn suggerisce_ora_locale_con_windows_e_utc() {
    let prova = Prova::nuova("dualboot-windows-utc");
    prova.scrivi_dischi(
        r#"{"blockdevices":[
            {"parttype":"E3C9E316-0B5C-4DB8-817D-F92DF00215AE"},
            {"path":"/dev/sda2","fstype":"ntfs"}
        ]}"#,
    );
    verifica_successo(
        prova.esegui_dualboot(false, &[("TUMAS_TIMEDATECTL_VALORE", "  NO  ")]),
        &format!(
            "Windows: rilevato\nNTFS:\n  /dev/sda2  «senza etichetta»  sconosciuta  non montata\n\
             BitLocker: nessuna\nOrologio: UTC\n{CONSIGLIO_OROLOGIO}{CONSIGLIO_NTFS}"
        ),
    );
}

#[test]
fn riconosce_tipi_senza_distinzione_di_maiuscole() {
    let prova = Prova::nuova("dualboot-maiuscole");
    prova.scrivi_dischi(
        r#"{"blockdevices":[
            {"name":"sda1","fstype":"NTFS","children":[
                {"name":"sda2","fstype":"nTfS"},
                {"name":"sda3","parttype":"E3C9E316-0B5C-4DB8-817D-F92DF00215AE"},
                {"name":"sda4","fstype":"bitlocker"}
            ]}
        ]}"#,
    );
    verifica_successo(
        prova.esegui_dualboot(false, &[("TUMAS_TIMEDATECTL_VALORE", "YeS")]),
        &format!(
            concat!(
                "Windows: rilevato\nNTFS:\n",
                "  sda1  «senza etichetta»  sconosciuta  non montata\n",
                "  sda2  «senza etichetta»  sconosciuta  non montata\n",
                "BitLocker:\n  sda4  sconosciuta\nOrologio: ora locale\n{}{}"
            ),
            NOTA_BITLOCKER, CONSIGLIO_NTFS
        ),
    );
    prova.scrivi_dischi(r#"{"blockdevices":[{"name":"sda4","fstype":"bitlocker"}]}"#);
    verifica_successo(
        prova.esegui_dualboot(false, &[]),
        &format!(
            "Windows: rilevato\nNTFS: nessuna\nBitLocker:\n  sda4  sconosciuta\nOrologio: ora locale\n{NOTA_BITLOCKER}"
        ),
    );
}

#[test]
fn usa_il_primo_montaggio_e_gestisce_le_etichette_assenti() {
    let prova = Prova::nuova("dualboot-punti-di-montaggio");
    prova.scrivi_dischi(
        r#"{"blockdevices":[
            {"name":"sda1","fstype":"ntfs","label":null,"mountpoints":["/mnt/uno","/mnt/due"]},
            {"fstype":"ntfs","label":"   ","mountpoints":[null,"","/mnt/valido"]}
        ]}"#,
    );
    verifica_successo(
        prova.esegui_dualboot(false, &[]),
        &format!(
            concat!(
                "Windows: non rilevato\nNTFS:\n",
                "  sda1  «senza etichetta»  sconosciuta  montata in /mnt/uno\n",
                "  sconosciuto  «senza etichetta»  sconosciuta  montata in /mnt/valido\n",
                "BitLocker: nessuna\nOrologio: ora locale\n{}"
            ),
            CONSIGLIO_NTFS
        ),
    );
    let output = prova.esegui_dualboot(true, &[]);
    assert!(output.stderr.is_empty(), "{output:?}");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "windows": false,
            "ntfs": [
                {"percorso": "sda1", "etichetta": null, "dimensione": "sconosciuta", "montaggio": "/mnt/uno"},
                {"percorso": "sconosciuto", "etichetta": null, "dimensione": "sconosciuta", "montaggio": "/mnt/valido"}
            ],
            "bitlocker": [],
            "orologio_locale": true
        })
    );
}

#[test]
fn formatta_le_dimensioni_del_dualboot() {
    let prova = Prova::nuova("dualboot-dimensioni");
    prova.scrivi_dischi(
        r#"{"blockdevices":[
            {"fstype":"ntfs","size":0},
            {"fstype":"ntfs","size":1023},
            {"fstype":"ntfs","size":1024},
            {"fstype":"ntfs","size":1536},
            {"fstype":"ntfs","size":1048576},
            {"fstype":"ntfs","size":1099511627776}
        ]}"#,
    );
    let output = prova.esegui_dualboot(true, &[]);
    assert!(output.stderr.is_empty(), "{output:?}");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let dimensioni: Vec<&str> = json["ntfs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|partizione| partizione["dimensione"].as_str().unwrap())
        .collect();
    assert_eq!(
        dimensioni,
        ["0 B", "1023 B", "1,0 KiB", "1,5 KiB", "1,0 MiB", "1,0 TiB"]
    );
}

#[test]
fn segnala_lsblk_fallito() {
    let prova = Prova::nuova("dualboot-lsblk-fallito");
    let variabili = [("TUMAS_LSBLK_USCITA", "1")];
    let avviso = "Avviso: impossibile leggere i dischi: lsblk è uscito con codice 1.\n";
    let output = prova.esegui_dualboot(false, &variabili);
    assert_eq!(output.stdout, DISCHI_SCONOSCIUTI.as_bytes());
    assert_eq!(output.stderr, avviso.as_bytes());
    let output = prova.esegui_dualboot(true, &variabili);
    assert_eq!(output.stderr, avviso.as_bytes());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"windows": null, "ntfs": null, "bitlocker": null, "orologio_locale": true})
    );
}

#[test]
fn segnala_lsblk_assente() {
    let prova = Prova::nuova("dualboot-lsblk-assente");
    let output = prova
        .comando(&["dualboot"])
        .env("TUMAS_LSBLK", prova.0.join("assente"))
        .output()
        .unwrap();
    prova.verifica_chiamate_dualboot(false, true);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, DISCHI_SCONOSCIUTI.as_bytes());
    let avviso = String::from_utf8(output.stderr).unwrap();
    assert!(
        avviso.starts_with("Avviso: impossibile leggere i dischi: lsblk non è disponibile: "),
        "{avviso}"
    );
}

#[test]
fn segnala_json_di_lsblk_non_valido() {
    let prova = Prova::nuova("dualboot-lsblk-json-errato");
    prova.scrivi_dischi("non json");
    let output = prova.esegui_dualboot(false, &[]);
    assert_eq!(output.stdout, DISCHI_SCONOSCIUTI.as_bytes());
    let avviso = String::from_utf8(output.stderr).unwrap();
    assert!(
        avviso.starts_with("Avviso: impossibile leggere i dischi: Output di lsblk non valido: "),
        "{avviso}"
    );
}

#[test]
fn segnala_timedatectl_fallito() {
    let prova = Prova::nuova("dualboot-timedatectl-fallito");
    prova.scrivi_dischi(DISCO_CON_MSR);
    let variabili = [("TUMAS_TIMEDATECTL_USCITA", "1")];
    let avviso = "Avviso: impossibile leggere l'orologio: timedatectl è uscito con codice 1.\n";
    let output = prova.esegui_dualboot(false, &variabili);
    assert_eq!(output.stdout, OROLOGIO_SCONOSCIUTO.as_bytes());
    assert_eq!(output.stderr, avviso.as_bytes());
    let output = prova.esegui_dualboot(true, &variabili);
    assert_eq!(output.stderr, avviso.as_bytes());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"windows": true, "ntfs": [], "bitlocker": [], "orologio_locale": null})
    );
}

#[test]
fn segnala_risposta_di_timedatectl_non_valida() {
    let prova = Prova::nuova("dualboot-timedatectl-risposta-errata");
    prova.scrivi_dischi(DISCO_CON_MSR);
    let output = prova.esegui_dualboot(false, &[("TUMAS_TIMEDATECTL_VALORE", "forse")]);
    assert_eq!(output.stdout, OROLOGIO_SCONOSCIUTO.as_bytes());
    assert_eq!(
        output.stderr,
        "Avviso: impossibile leggere l'orologio: Risposta di timedatectl non valida: «forse».\n"
            .as_bytes()
    );
}

#[test]
fn segnala_timedatectl_assente() {
    let prova = Prova::nuova("dualboot-timedatectl-assente");
    prova.scrivi_dischi(DISCO_CON_MSR);
    let output = prova
        .comando(&["dualboot"])
        .env("TUMAS_TIMEDATECTL", prova.0.join("assente"))
        .output()
        .unwrap();
    prova.verifica_chiamate_dualboot(true, false);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, OROLOGIO_SCONOSCIUTO.as_bytes());
    let avviso = String::from_utf8(output.stderr).unwrap();
    assert!(
        avviso
            .starts_with("Avviso: impossibile leggere l'orologio: timedatectl non è disponibile: "),
        "{avviso}"
    );
}

const PROGRAMMI_VM: &[&str] = &["winboat", "podman", "podman-compose", "xfreerdp"];
const SPAZIO_VM: &[(&str, &str)] = &[("TUMAS_DF_DISPONIBILI", "107374182400")];
const PRONTO_VM: &str = "Pronto per Windows in macchina virtuale: si\n";
const NON_PRONTO_VM: &str = "Pronto per Windows in macchina virtuale: no. Manca: ";

fn json_vm(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).unwrap()
}

fn verifica_controllo_vm(output: &Output, righe: &str, esito: &str) {
    let testo = std::str::from_utf8(&output.stdout).unwrap();
    assert!(testo.contains(righe), "{testo}");
    assert!(testo.ends_with(esito), "{testo}");
}

#[test]
fn mostra_vm_pronta_in_testo_e_json() {
    let prova = Prova::nuova("vm-pronta");
    let bin = prova.prepara_vm();
    verifica_successo(
        prova.esegui_vm(false, &bin, SPAZIO_VM),
        "\
Virtualizzazione: attiva
KVM: disponibile
RAM: 32,0 GiB (consigliata)
Spazio libero: 100,0 GiB
WinBoat: presente
Podman: presente
podman-compose: presente
FreeRDP: presente
Nota: Windows e la licenza non sono inclusi.
Pronto per Windows in macchina virtuale: si
",
    );
    let atteso_df = format!("---\n--output=avail\n-B1\n{}\n", prova.0.display());
    assert_eq!(fs::read_to_string(prova.registro("df")).unwrap(), atteso_df);
    verifica_successo(
        prova.esegui_vm(true, &bin, SPAZIO_VM),
        r#"{
  "virtualizzazione": true,
  "kvm": true,
  "ram_byte": 34359738368,
  "ram_livello": "consigliata",
  "spazio_libero_byte": 107374182400,
  "programmi": {
    "winboat": true,
    "podman": true,
    "podman_compose": true,
    "freerdp": true
  },
  "pronto": true,
  "mancanti": []
}
"#,
    );
}

#[test]
fn riconosce_svm_per_la_vm() {
    let prova = Prova::nuova("vm-svm");
    let bin = prova.prepara_vm();
    prova.scrivi_cpuinfo("processor: 0\nflags: fpu svm mmx\n");
    let output = prova.esegui_vm(false, &bin, SPAZIO_VM);
    verifica_controllo_vm(&output, "Virtualizzazione: attiva\n", PRONTO_VM);
    assert!(output.stderr.is_empty());
}

#[test]
fn segnala_virtualizzazione_vm_non_attiva() {
    let prova = Prova::nuova("vm-senza-flag");
    let bin = prova.prepara_vm();
    for cpuinfo in [
        "processor: 0\nflags: fpu vmx_extra SVm\nvmx flags: vmx svm\n",
        "processor: 0\nvmx flags: vmx svm\n",
    ] {
        prova.scrivi_cpuinfo(cpuinfo);
        let output = prova.esegui_vm(false, &bin, SPAZIO_VM);
        verifica_controllo_vm(
            &output,
            "Virtualizzazione: non attiva\nConsiglio: attiva VT-x o AMD-V nel BIOS o UEFI.\n",
            &format!("{NON_PRONTO_VM}virtualizzazione.\n"),
        );
        assert!(output.stderr.is_empty());
        let json = json_vm(&prova.esegui_vm(true, &bin, SPAZIO_VM));
        assert_eq!(json["virtualizzazione"], false);
        assert_eq!(json["mancanti"], serde_json::json!(["virtualizzazione"]));
        assert_eq!(json["pronto"], false);
    }
}

#[test]
fn segnala_kvm_non_disponibile_per_la_vm() {
    let prova = Prova::nuova("vm-senza-kvm");
    let bin = prova.prepara_vm();
    prova.imposta_kvm(false);
    let output = prova.esegui_vm(false, &bin, SPAZIO_VM);
    verifica_controllo_vm(
        &output,
        "KVM: non disponibile\nConsiglio: verifica che /dev/kvm esista e che il tuo utente possa aprirlo (gruppo kvm).\n",
        &format!("{NON_PRONTO_VM}kvm.\n"),
    );
    assert!(output.stderr.is_empty());
    let json = json_vm(&prova.esegui_vm(true, &bin, SPAZIO_VM));
    assert_eq!(json["kvm"], false);
    assert_eq!(json["mancanti"], serde_json::json!(["kvm"]));
}

#[test]
fn distingue_i_livelli_di_ram_per_la_vm() {
    let prova = Prova::nuova("vm-livelli-ram");
    let bin = prova.prepara_vm();
    for (kilobyte, riga, messaggio, pronta) in [
        (
            4194304,
            "RAM: 4,0 GiB (insufficiente)\n",
            "Consiglio: servono almeno 8 GiB di RAM: Windows in macchina virtuale ne usa almeno 4 e il resto serve al sistema.\n",
            false,
        ),
        (
            8388608,
            "RAM: 8,0 GiB (sufficiente)\n",
            "Nota: la RAM basta appena per Windows in macchina virtuale.\n",
            true,
        ),
        (
            12582912,
            "RAM: 12,0 GiB (sufficiente)\n",
            "Nota: la RAM basta appena per Windows in macchina virtuale.\n",
            true,
        ),
        (16777216, "RAM: 16,0 GiB (consigliata)\n", "", true),
        (33554432, "RAM: 32,0 GiB (consigliata)\n", "", true),
    ] {
        prova.scrivi_meminfo(&format!("MemTotal: {kilobyte} kB\n"));
        let output = prova.esegui_vm(false, &bin, SPAZIO_VM);
        let non_pronta = format!("{NON_PRONTO_VM}ram.\n");
        verifica_controllo_vm(
            &output,
            &format!("{riga}{messaggio}Spazio libero:"),
            if pronta { PRONTO_VM } else { &non_pronta },
        );
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn controlla_lo_spazio_in_home_per_la_vm() {
    let prova = Prova::nuova("vm-spazio");
    let bin = prova.prepara_vm();
    for (byte, righe, pronta) in [
        (
            "33285996544",
            "Spazio libero: 31,0 GiB\nConsiglio: libera almeno 32 GiB nella cartella HOME per Windows in macchina virtuale.\n",
            false,
        ),
        ("34359738368", "Spazio libero: 32,0 GiB\n", true),
        ("35433480192", "Spazio libero: 33,0 GiB\n", true),
    ] {
        let variabili = [("TUMAS_DF_DISPONIBILI", byte)];
        let output = prova.esegui_vm(false, &bin, &variabili);
        let non_pronta = format!("{NON_PRONTO_VM}spazio.\n");
        verifica_controllo_vm(
            &output,
            &format!("{righe}WinBoat:"),
            if pronta { PRONTO_VM } else { &non_pronta },
        );
        assert!(output.stderr.is_empty());
        let json = json_vm(&prova.esegui_vm(true, &bin, &variabili));
        assert_eq!(json["pronto"], pronta);
    }
}

#[test]
fn segnala_i_programmi_vm_mancanti_e_accetta_sdl_freerdp() {
    let prova = Prova::nuova("vm-programmi");
    prova.prepara_vm();
    let vuota = prova.prepara_programmi("bin-vuota", &[]);
    let output = prova.esegui_vm(false, &vuota, SPAZIO_VM);
    verifica_controllo_vm(
        &output,
        "\
WinBoat: non presente
Podman: non presente
podman-compose: non presente
FreeRDP: non presente
Consiglio: installa i programmi mancanti: WinBoat, Podman, podman-compose, FreeRDP.
Nota: Windows e la licenza non sono inclusi.
",
        &format!("{NON_PRONTO_VM}winboat, podman, podman_compose, freerdp.\n"),
    );
    assert!(output.stderr.is_empty());
    let json = json_vm(&prova.esegui_vm(true, &vuota, SPAZIO_VM));
    assert_eq!(
        json["mancanti"],
        serde_json::json!(["winboat", "podman", "podman_compose", "freerdp"])
    );

    let freerdp = prova.prepara_programmi("bin-freerdp", &["sdl-freerdp"]);
    let output = prova.esegui_vm(false, &freerdp, SPAZIO_VM);
    verifica_controllo_vm(
        &output,
        "FreeRDP: presente\nConsiglio: installa i programmi mancanti: WinBoat, Podman, podman-compose.\n",
        &format!("{NON_PRONTO_VM}winboat, podman, podman_compose.\n"),
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn cerca_solo_file_eseguibili_nel_path_per_la_vm() {
    let prova = Prova::nuova("vm-path");
    let bin = prova.prepara_vm();
    let winboat = bin.join("winboat");
    fs::set_permissions(winboat, fs::Permissions::from_mode(0o600)).unwrap();
    fs::remove_file(bin.join("podman")).unwrap();
    fs::create_dir(bin.join("podman")).unwrap();
    let compose = bin.join("podman-compose");
    fs::rename(&compose, bin.join("compose")).unwrap();
    std::os::unix::fs::symlink("compose", compose).unwrap();
    let json = json_vm(&prova.esegui_vm(true, &bin, SPAZIO_VM));
    assert_eq!(json["mancanti"], serde_json::json!(["winboat", "podman"]));
}

#[test]
fn segnala_cpuinfo_assente_per_la_vm() {
    let prova = Prova::nuova("vm-senza-cpuinfo");
    let bin = prova.prepara_vm();
    fs::remove_file(prova.0.join("proc/cpuinfo")).unwrap();
    let output = prova.esegui_vm(false, &bin, SPAZIO_VM);
    verifica_controllo_vm(
        &output,
        "Virtualizzazione: sconosciuta\nConsiglio: non è stato possibile leggere /proc/cpuinfo.\n",
        &format!("{NON_PRONTO_VM}virtualizzazione.\n"),
    );
    assert!(
        output
            .stderr
            .starts_with(b"Avviso: impossibile leggere la virtualizzazione: ")
    );
}

#[test]
fn segnala_memtotal_assente_per_la_vm() {
    let prova = Prova::nuova("vm-senza-memtotal");
    let bin = prova.prepara_vm();
    prova.scrivi_meminfo("MemFree: 4194304 kB\n");
    let output = prova.esegui_vm(false, &bin, SPAZIO_VM);
    verifica_controllo_vm(
        &output,
        "RAM: sconosciuta\nConsiglio: non è stato possibile leggere /proc/meminfo.\n",
        &format!("{NON_PRONTO_VM}ram.\n"),
    );
    assert_eq!(
        output.stderr,
        b"Avviso: impossibile leggere la RAM: voce MemTotal assente\n"
    );
}

#[test]
fn segnala_memtotal_non_valido_per_la_vm() {
    let prova = Prova::nuova("vm-memtotal-non-valido");
    let bin = prova.prepara_vm();
    for valore in ["molta", "18446744073709551615"] {
        prova.scrivi_meminfo(&format!("MemTotal: {valore} kB\n"));
        let output = prova.esegui_vm(true, &bin, SPAZIO_VM);
        assert!(json_vm(&output)["ram_byte"].is_null());
        assert_eq!(
            output.stderr,
            format!(
                "Avviso: impossibile leggere la RAM: valore di MemTotal non valido: «{valore}».\n"
            )
            .as_bytes()
        );
    }
}

#[test]
fn segnala_df_fallito_per_la_vm() {
    let prova = Prova::nuova("vm-df-fallito");
    let bin = prova.prepara_vm();
    let output = prova.esegui_vm(false, &bin, &[("TUMAS_DF_USCITA", "1")]);
    verifica_controllo_vm(
        &output,
        "Spazio libero: sconosciuto\nConsiglio: non è stato possibile controllare lo spazio libero nella cartella HOME.\n",
        &format!("{NON_PRONTO_VM}spazio.\n"),
    );
    assert_eq!(
        output.stderr,
        format!(
            "Avviso: Impossibile controllare lo spazio libero in «{}»: df è uscito con codice 1.\n",
            prova.0.display()
        )
        .as_bytes()
    );
}

#[test]
fn segnala_home_vuota_per_la_vm() {
    let prova = Prova::nuova("vm-home-vuota");
    let bin = prova.prepara_vm();
    let output = prova.esegui_vm(true, &bin, &[("HOME", "")]);
    let json = json_vm(&output);
    assert!(json["spazio_libero_byte"].is_null());
    assert_eq!(json["mancanti"], serde_json::json!(["spazio"]));
    assert_eq!(output.stderr, b"Avviso: HOME non impostata\n");
    assert!(!prova.registro("df").exists());
}

#[test]
fn mostra_i_controlli_vm_non_verificabili_in_json() {
    let prova = Prova::nuova("vm-json-null");
    prova.imposta_kvm(true);
    let bin = prova.prepara_programmi("bin-tutto", PROGRAMMI_VM);
    let output = prova.esegui_vm(true, &bin, &[("TUMAS_DF_USCITA", "1")]);
    assert_eq!(
        json_vm(&output),
        serde_json::json!({
            "virtualizzazione": null,
            "kvm": true,
            "ram_byte": null,
            "ram_livello": null,
            "spazio_libero_byte": null,
            "programmi": {
                "winboat": true,
                "podman": true,
                "podman_compose": true,
                "freerdp": true
            },
            "pronto": false,
            "mancanti": ["virtualizzazione", "ram", "spazio"]
        })
    );
    let stderr = std::str::from_utf8(&output.stderr).unwrap();
    let righe: Vec<_> = stderr.lines().collect();
    assert_eq!(righe.len(), 3, "{stderr}");
    assert!(righe[0].starts_with("Avviso: impossibile leggere la virtualizzazione: "));
    assert!(righe[1].starts_with("Avviso: impossibile leggere la RAM: "));
    assert!(righe[2].starts_with("Avviso: Impossibile controllare lo spazio libero in "));
}

#[test]
fn mostra_vm_pronta_in_inglese_con_lo_stesso_json() {
    let prova = Prova::nuova("vm-pronta-en");
    let bin = prova.prepara_vm();
    let variabili = [SPAZIO_VM[0], ("TUMAS_LINGUA", "en")];
    verifica_successo(
        prova.esegui_vm(false, &bin, &variabili),
        "\
Virtualization: enabled
KVM: available
RAM: 32,0 GiB (recommended)
Free space: 100,0 GiB
WinBoat: present
Podman: present
podman-compose: present
FreeRDP: present
Note: Windows and the license are not included.
Ready for Windows in a virtual machine: yes
",
    );
    let italiano = prova.esegui_vm(true, &bin, SPAZIO_VM);
    let inglese = prova.esegui_vm(true, &bin, &variabili);
    assert_eq!(inglese.stdout, italiano.stdout);
    assert!(inglese.stderr.is_empty());
}

#[test]
fn segnala_virtualizzazione_kvm_e_livelli_ram_in_inglese() {
    let prova = Prova::nuova("vm-requisiti-en");
    let bin = prova.prepara_vm();
    let variabili = [SPAZIO_VM[0], ("TUMAS_LINGUA", "en")];
    prova.scrivi_cpuinfo("flags: fpu\n");
    prova.imposta_kvm(false);
    for (kilobyte, righe, mancanti) in [
        (
            4194304,
            "RAM: 4,0 GiB (insufficient)\nHint: at least 8 GiB of RAM are required: Windows in a virtual machine uses at least 4 and the rest is for the system.\n",
            "virtualization, kvm, ram",
        ),
        (
            8388608,
            "RAM: 8,0 GiB (sufficient)\nNote: the RAM is just enough for Windows in a virtual machine.\n",
            "virtualization, kvm",
        ),
    ] {
        prova.scrivi_meminfo(&format!("MemTotal: {kilobyte} kB\n"));
        let output = prova.esegui_vm(false, &bin, &variabili);
        verifica_successo(
            output,
            &format!(
                "\
Virtualization: disabled
Hint: enable VT-x or AMD-V in the BIOS or UEFI.
KVM: not available
Hint: check that /dev/kvm exists and that your user can open it (kvm group).
{righe}Free space: 100,0 GiB
WinBoat: present
Podman: present
podman-compose: present
FreeRDP: present
Note: Windows and the license are not included.
Ready for Windows in a virtual machine: no. Missing: {mancanti}.
"
            ),
        );
    }
}

#[test]
fn segnala_spazio_e_programmi_mancanti_in_inglese() {
    let prova = Prova::nuova("vm-spazio-programmi-en");
    prova.prepara_vm();
    let bin = prova.prepara_programmi("bin-vuota", &[]);
    let variabili = [
        ("TUMAS_DF_DISPONIBILI", "33285996544"),
        ("TUMAS_LINGUA", "en"),
    ];
    let output = prova.esegui_vm(false, &bin, &variabili);
    verifica_controllo_vm(
        &output,
        "\
Free space: 31,0 GiB
Hint: free at least 32 GiB in the HOME folder for Windows in a virtual machine.
WinBoat: not present
Podman: not present
podman-compose: not present
FreeRDP: not present
Hint: install the missing programs: WinBoat, Podman, podman-compose, FreeRDP.
Note: Windows and the license are not included.
",
        "Ready for Windows in a virtual machine: no. Missing: space, winboat, podman, podman-compose, freerdp.\n",
    );
    assert!(output.stderr.is_empty());
    let json = json_vm(&prova.esegui_vm(true, &bin, &variabili));
    assert_eq!(
        json["mancanti"],
        json!(["spazio", "winboat", "podman", "podman_compose", "freerdp"])
    );
}

#[test]
fn segnala_controlli_vm_sconosciuti_in_inglese() {
    let prova = Prova::nuova("vm-errori-en");
    fs::create_dir_all(prova.0.join("dev/kvm")).unwrap();
    let bin = prova.prepara_programmi("bin-tutto", PROGRAMMI_VM);
    for (variabile_df, avviso) in [
        (
            Some(("TUMAS_DF_DISPONIBILI", "invalid")),
            "invalid df response: \"invalid\".",
        ),
        (Some(("TUMAS_DF", "./df-assente")), "df is not available: "),
        (None, "Warning: HOME is not set"),
    ] {
        let esegui = |json| {
            let mut comando = prova.comando_vm(json, &bin);
            comando.env("TUMAS_LINGUA", "en");
            if let Some((chiave, valore)) = variabile_df {
                comando.env(chiave, valore);
            } else {
                comando.env_remove("HOME");
            }
            let output = comando.output().unwrap();
            assert!(output.status.success(), "{output:?}");
            output
        };
        let output = esegui(false);
        let stdout = std::str::from_utf8(&output.stdout).unwrap();
        for riga in [
            "Virtualization: unknown\nHint: /proc/cpuinfo could not be read.",
            "RAM: unknown\nHint: /proc/meminfo could not be read.",
            "Free space: unknown\nHint: the free space in the HOME folder could not be checked.",
        ] {
            assert!(stdout.contains(riga), "{stdout}");
        }
        let json = esegui(true);
        assert_eq!(json.stderr, output.stderr);
        let stderr = std::str::from_utf8(&output.stderr).unwrap();
        assert!(stderr.starts_with("Warning: cannot read virtualization: "));
        assert!(stderr.contains("\nWarning: cannot open /dev/kvm: "));
        assert!(stderr.contains("\nWarning: cannot read RAM: "), "{stderr}");
        assert!(stderr.lines().nth(3).unwrap().starts_with("Warning: "));
        assert!(stderr.contains(avviso), "{stderr}");
        let json = json_vm(&json);
        for chiave in [
            "virtualizzazione",
            "ram_byte",
            "ram_livello",
            "spazio_libero_byte",
        ] {
            assert_eq!(json.get(chiave), Some(&Value::Null));
        }
        assert_eq!(
            json["mancanti"],
            json!(["virtualizzazione", "kvm", "ram", "spazio"])
        );
    }
}
