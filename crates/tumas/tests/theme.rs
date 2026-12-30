#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{self, Command, Output},
};

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-theme-{}-{nome}", process::id()));
        fs::create_dir(&cartella).unwrap();
        let prova = Self(cartella);
        for comando in ["apply", "kwrite"] {
            prova.script(
                comando,
                &format!("printf '%s %s\\n' '{comando}' \"$*\" >> \"$TUMAS_REGISTRO\""),
            );
        }
        prova
    }

    fn script(&self, nome: &str, corpo: &str) {
        let percorso = self.0.join(nome);
        fs::write(&percorso, format!("#!/bin/sh\n{corpo}\n")).unwrap();
        fs::set_permissions(percorso, fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn esegui(&self, argomenti: &[&str], ora: Option<&str>) -> Output {
        self.esegui_in_lingua(argomenti, ora, "it")
    }

    fn esegui_in_lingua(&self, argomenti: &[&str], ora: Option<&str>, lingua: &str) -> Output {
        let registro = self.0.join("registro");
        fs::write(&registro, "").unwrap();
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .arg("theme")
            .args(argomenti)
            .env("TUMAS_LINGUA", lingua)
            .env("TUMAS_PLASMA_APPLY_LOOKANDFEEL", self.0.join("apply"))
            .env("TUMAS_KWRITECONFIG6", self.0.join("kwrite"))
            .env("TUMAS_REGISTRO", registro)
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}", self.0.join("bus-inesistente").display()),
            )
            .env("PATH", &self.0)
            .env_remove("TUMAS_ORA");
        if let Some(ora) = ora {
            comando.env("TUMAS_ORA", ora);
        }
        comando.output().unwrap()
    }

    fn chiamate(&self) -> String {
        fs::read_to_string(self.0.join("registro")).unwrap()
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const PALETTE: [(&str, &str, &str, &str); 5] = [
    ("tumas-it", "tumasitchiaro", "tumasit", "TumasIT"),
    ("solarized", "solarizedchiaro", "solarized", "Solarized"),
    (
        "tumas-net",
        "tumasdevelopmentchiaro",
        "tumasdevelopment",
        "TumasDevelopment",
    ),
    (
        "tumas-org",
        "tumasfoundation",
        "tumasfoundationscuro",
        "TumasFoundation",
    ),
    (
        "tumas-contrasto",
        "tumasaltocontrastochiaro",
        "tumasaltocontrastoscuro",
        "TumasAltoContrasto",
    ),
];

const KDE: &str = "kwrite --file kdeglobals --group KDE --key";
const USO: &str = "Uso: tumas theme set PALETTE {light,dark,auto}\n";

fn sfondo(cartella: &str, immagini: &str) -> String {
    ["Image", "PreviewImage"]
        .map(|chiave| {
            format!(
                "kwrite --file kscreenlockerrc --group Greeter --group Wallpaper \
                 --group org.kde.image --group General --key {chiave} \
                 file:///usr/share/wallpapers/{cartella}/contents/{immagini}/3840x2160.png\n"
            )
        })
        .concat()
}

fn verifica_successo(output: Output, testo: &str) {
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, testo.as_bytes());
    assert!(output.stderr.is_empty(), "{output:?}");
}

fn verifica_errore(output: Output) -> String {
    assert!(!output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn elenca_le_palette() {
    let prova = Prova::nuova("elenco");
    verifica_successo(
        prova.esegui(&["list"], None),
        "tumas-it: chiara e scura\nsolarized: chiara e scura\ntumas-net: chiara e scura\n\
         tumas-org: chiara e scura\ntumas-contrasto: chiara e scura\n",
    );
    assert!(prova.chiamate().is_empty());
}

#[test]
fn elenca_le_palette_in_inglese() {
    let prova = Prova::nuova("elenco-inglese");
    verifica_successo(
        prova.esegui_in_lingua(&["list"], None, "en"),
        "tumas-it: light and dark\nsolarized: light and dark\ntumas-net: light and dark\n\
         tumas-org: light and dark\ntumas-contrasto: light and dark\n",
    );
    assert!(prova.chiamate().is_empty());
}

#[test]
fn imposta_varianti_manuali() {
    let prova = Prova::nuova("manuale");
    for (nome, chiaro, scuro, cartella) in PALETTE {
        for (variante, tema, immagini) in
            [("light", chiaro, "images"), ("dark", scuro, "images_dark")]
        {
            verifica_successo(prova.esegui(&["set", nome, variante], None), "");
            assert_eq!(
                prova.chiamate(),
                format!(
                    "apply -a org.tumas.{tema}.desktop\n{KDE} AutomaticLookAndFeel false\n{}",
                    sfondo(cartella, immagini)
                ),
                "{nome} {variante}"
            );
        }
    }
}

fn chiamate_auto(chiaro: &str, scuro: &str, cartella: &str, giorno: bool, data: &str) -> String {
    let (tema, immagini) = if giorno {
        (chiaro, "images")
    } else {
        (scuro, "images_dark")
    };
    format!(
        "{data}apply -a org.tumas.{tema}.desktop\n\
         {KDE} DefaultLightLookAndFeel org.tumas.{chiaro}.desktop\n\
         {KDE} DefaultDarkLookAndFeel org.tumas.{scuro}.desktop\n\
         {}\
         kwrite --notify --file kdeglobals --group KDE --key AutomaticLookAndFeel true\n",
        sfondo(cartella, immagini)
    )
}

#[test]
fn imposta_giorno_e_notte_per_ogni_palette() {
    let prova = Prova::nuova("automatico");
    for (nome, chiaro, scuro, cartella) in PALETTE {
        for (ora, giorno) in [("12", true), ("22", false)] {
            verifica_successo(prova.esegui(&["set", nome, "auto"], Some(ora)), "");
            assert_eq!(
                prova.chiamate(),
                chiamate_auto(chiaro, scuro, cartella, giorno, ""),
                "{nome}, ora {ora}"
            );
        }
    }
}

#[test]
fn verifica_limiti_e_ore_non_valide() {
    let prova = Prova::nuova("ore");
    let (nome, chiaro, scuro, cartella) = PALETTE[0];
    for (ora, giorno) in [
        ("06", false),
        ("07", true),
        ("18", true),
        ("19", false),
        ("24", false),
        ("", false),
        ("non valida", false),
    ] {
        verifica_successo(prova.esegui(&["set", nome, "auto"], Some(ora)), "");
        assert_eq!(
            prova.chiamate(),
            chiamate_auto(chiaro, scuro, cartella, giorno, ""),
            "ora {ora:?}"
        );
    }
}

#[test]
fn usa_date_se_ora_non_impostata() {
    let prova = Prova::nuova("date");
    let (nome, chiaro, scuro, cartella) = PALETTE[0];
    for (risposta, giorno) in [
        ("printf '07\\n'", true),
        ("printf '24\\n'", false),
        ("printf '07\\n'; exit 2", false),
    ] {
        prova.script(
            "date",
            &format!("printf 'date %s\\n' \"$*\" >> \"$TUMAS_REGISTRO\"\n{risposta}"),
        );
        verifica_successo(prova.esegui(&["set", nome, "auto"], None), "");
        assert_eq!(
            prova.chiamate(),
            chiamate_auto(chiaro, scuro, cartella, giorno, "date +%H\n")
        );
    }
}

#[test]
fn rifiuta_argomenti_non_validi_senza_chiamate() {
    let prova = Prova::nuova("argomenti");
    for (argomenti, errore) in [
        (
            &["set", "sconosciuta", "auto"][..],
            "Palette sconosciuta: sconosciuta\n",
        ),
        (
            &["set", "tumas-it", "giallo"][..],
            "Variante sconosciuta: giallo\n",
        ),
        (&["set", "tumas-it"][..], ""),
        (&["set"][..], ""),
    ] {
        assert_eq!(
            verifica_errore(prova.esegui(argomenti, None)),
            format!("{errore}{USO}")
        );
        assert!(prova.chiamate().is_empty());
    }
}

#[test]
fn rifiuta_la_palette_riservata_al_desktop_per_avvio() {
    let prova = Prova::nuova("avvio-solo-desktop");
    for (lingua, errore) in [
        ("it", "Palette riservata al desktop: tumas-contrasto.\n"),
        ("en", "Desktop-only palette: tumas-contrasto.\n"),
    ] {
        for variante in ["light", "dark"] {
            assert_eq!(
                verifica_errore(prova.esegui_in_lingua(
                    &["boot", "tumas-contrasto", variante],
                    None,
                    lingua
                )),
                errore
            );
            assert!(prova.chiamate().is_empty());
        }
    }
}

#[test]
fn rifiuta_le_varianti_italiane() {
    let prova = Prova::nuova("varianti-italiane");
    for (comando, uso) in [
        ("set", USO),
        ("boot", "Uso: tumas theme boot PALETTE {light,dark}\n"),
    ] {
        for variante in ["chiaro", "scuro"] {
            assert_eq!(
                verifica_errore(prova.esegui(&[comando, "tumas-it", variante], None)),
                format!("Variante sconosciuta: {variante}\n{uso}")
            );
            assert!(prova.chiamate().is_empty());
        }
    }
}

#[test]
fn segnala_argomenti_non_validi_in_inglese() {
    let prova = Prova::nuova("argomenti-inglese");
    for (comando, uso) in [
        ("set", "Usage: tumas theme set PALETTE {light,dark,auto}\n"),
        ("boot", "Usage: tumas theme boot PALETTE {light,dark}\n"),
    ] {
        for (argomenti, errore) in [
            (
                &[comando, "unknown", "light"][..],
                "Unknown palette: unknown\n",
            ),
            (
                &[comando, "tumas-it", "yellow"][..],
                "Unknown variant: yellow\n",
            ),
            (&[comando, "tumas-it"][..], ""),
            (&[comando][..], ""),
        ] {
            assert_eq!(
                verifica_errore(prova.esegui_in_lingua(argomenti, None, "en")),
                format!("{errore}{uso}")
            );
            assert!(prova.chiamate().is_empty());
        }
    }
}

#[test]
fn segnala_comando_inesistente() {
    let prova = Prova::nuova("inesistente");
    let percorso = prova.0.join("apply");
    fs::remove_file(&percorso).unwrap();
    for (lingua, prefisso) in [("it", "Impossibile eseguire"), ("en", "Cannot run")] {
        let errore =
            verifica_errore(prova.esegui_in_lingua(&["set", "tumas-it", "light"], None, lingua));
        assert!(
            errore.starts_with(&format!("{prefisso} {}: ", percorso.display())),
            "{errore}"
        );
        assert!(prova.chiamate().is_empty());
    }
}

#[test]
fn si_ferma_al_primo_comando_fallito() {
    let prova = Prova::nuova("fallito");
    prova.script(
        "kwrite",
        "printf 'kwrite %s\\n' \"$*\" >> \"$TUMAS_REGISTRO\"\nexit 42",
    );
    let percorso = prova.0.join("kwrite");
    let nome = percorso.display();
    for (lingua, atteso) in [
        (
            "it",
            format!("Il comando {nome} è fallito con codice 42.\n"),
        ),
        ("en", format!("Command {nome} failed with code 42.\n")),
    ] {
        assert_eq!(
            verifica_errore(prova.esegui_in_lingua(&["set", "tumas-it", "dark"], None, lingua)),
            atteso
        );
        assert_eq!(
            prova.chiamate(),
            format!("apply -a org.tumas.tumasit.desktop\n{KDE} AutomaticLookAndFeel false\n")
        );
    }
}

#[test]
fn non_attiva_auto_se_fallisce_la_scrittura_dello_sfondo() {
    let prova = Prova::nuova("auto-fallito");
    prova.script(
        "kwrite",
        "printf 'kwrite %s\\n' \"$*\" >> \"$TUMAS_REGISTRO\"\n\
         case \" $* \" in *' --key PreviewImage '*) exit 42 ;; esac",
    );
    let percorso = prova.0.join("kwrite");
    assert_eq!(
        verifica_errore(prova.esegui(&["set", "tumas-it", "auto"], Some("12"))),
        format!(
            "Il comando {} è fallito con codice 42.\n",
            percorso.display()
        )
    );
    assert_eq!(
        prova.chiamate(),
        format!(
            "apply -a org.tumas.tumasitchiaro.desktop\n\
             {KDE} DefaultLightLookAndFeel org.tumas.tumasitchiaro.desktop\n\
             {KDE} DefaultDarkLookAndFeel org.tumas.tumasit.desktop\n\
             {}",
            sfondo("TumasIT", "images")
        )
    );
}

#[test]
fn segnala_comando_interrotto() {
    let prova = Prova::nuova("interrotto");
    prova.script("apply", "kill -TERM $$");
    let percorso = prova.0.join("apply");
    let nome = percorso.display();
    for (lingua, atteso) in [
        ("it", format!("Il comando {nome} è stato interrotto.\n")),
        ("en", format!("Command {nome} was interrupted.\n")),
    ] {
        assert_eq!(
            verifica_errore(prova.esegui_in_lingua(&["set", "tumas-it", "light"], None, lingua)),
            atteso
        );
    }
}
