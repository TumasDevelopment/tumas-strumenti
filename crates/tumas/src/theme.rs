use std::{env, ffi::OsStr, process::Command};

use anyhow::{Context, Result, bail};
use clap::Subcommand;

use crate::{
    MODELLO_AIUTO, stampa_esito,
    tumasd::{ClientDbus, ClientTumasd, esegui_operazione},
};

const USO_SET: &str = "tumas theme set PALETTE {light,dark,auto}";
const USO_AVVIO: &str = "tumas theme boot PALETTE {light,dark}";

#[derive(Subcommand)]
pub(crate) enum Comando {
    #[command(
        name = "list",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas theme list"
    )]
    /// Elenca le palette disponibili
    Elenco,
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = USO_SET
    )]
    /// Imposta la palette e la variante
    Set {
        // Gli argomenti mancanti sono gestiti da esegui per mostrare l'uso in italiano.
        #[arg(hide = true)]
        palette: Option<String>,
        #[arg(hide = true)]
        variante: Option<String>,
    },
    #[command(
        name = "boot",
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = USO_AVVIO
    )]
    /// Imposta il tema di avvio per il prossimo riavvio
    Avvio {
        #[arg(hide = true)]
        palette: Option<String>,
        #[arg(hide = true)]
        variante: Option<String>,
    },
}

impl Comando {
    pub(crate) fn esegui(self) -> Result<()> {
        match self {
            Self::Elenco => {
                for palette in PALETTE {
                    println!("{}: chiara e scura", palette.nome);
                }
                Ok(())
            }
            Self::Set {
                palette: Some(palette),
                variante: Some(variante),
            } => imposta(&palette, &variante),
            Self::Set { .. } => bail!("Uso: {USO_SET}"),
            Self::Avvio {
                palette: Some(palette),
                variante: Some(variante),
            } => stampa_esito(esegui_tema_avvio(
                &mut ClientDbus::default(),
                &palette,
                &variante,
            )),
            Self::Avvio { .. } => bail!("Uso: {USO_AVVIO}"),
        }
    }
}

pub(crate) fn esegui_tema_avvio(
    client: &mut impl ClientTumasd,
    palette: &str,
    variante: &str,
) -> Result<&'static str> {
    if !PALETTE.iter().any(|voce| voce.nome == palette) {
        bail!("Palette sconosciuta: {palette}\nUso: {USO_AVVIO}");
    }
    if !matches!(variante, "chiaro" | "scuro") {
        bail!("Variante sconosciuta: {variante}\nUso: {USO_AVVIO}");
    }
    esegui_operazione(
        client,
        "tema di avvio",
        |client| client.imposta_tema_avvio(palette, variante),
        "Tema di avvio impostato. Sarà attivo dal prossimo riavvio.",
    )
}

struct Palette {
    nome: &'static str,
    chiaro: &'static str,
    scuro: &'static str,
    sfondi: &'static str,
}

const PALETTE: [Palette; 4] = [
    Palette {
        nome: "tumas-it",
        chiaro: "org.tumas.tumasitchiaro.desktop",
        scuro: "org.tumas.tumasit.desktop",
        sfondi: "TumasIT",
    },
    Palette {
        nome: "solarized",
        chiaro: "org.tumas.solarizedchiaro.desktop",
        scuro: "org.tumas.solarized.desktop",
        sfondi: "Solarized",
    },
    Palette {
        nome: "tumas-net",
        chiaro: "org.tumas.tumasdevelopmentchiaro.desktop",
        scuro: "org.tumas.tumasdevelopment.desktop",
        sfondi: "TumasDevelopment",
    },
    Palette {
        nome: "tumas-org",
        chiaro: "org.tumas.tumasfoundation.desktop",
        scuro: "org.tumas.tumasfoundationscuro.desktop",
        sfondi: "TumasFoundation",
    },
];

fn imposta(nome: &str, variante: &str) -> Result<()> {
    let palette = PALETTE
        .iter()
        .find(|palette| palette.nome == nome)
        .with_context(|| format!("Palette sconosciuta: {nome}\nUso: {USO_SET}"))?;
    if !matches!(variante, "chiaro" | "scuro" | "auto") {
        bail!("Variante sconosciuta: {variante}\nUso: {USO_SET}");
    }

    let apply = env::var_os("TUMAS_PLASMA_APPLY_LOOKANDFEEL")
        .unwrap_or_else(|| "plasma-apply-lookandfeel".into());
    let kwrite = env::var_os("TUMAS_KWRITECONFIG6").unwrap_or_else(|| "kwriteconfig6".into());
    let automatico = variante == "auto";
    let chiaro = if automatico {
        scrivi_kdeglobals(&kwrite, "DefaultLightLookAndFeel", palette.chiaro)?;
        scrivi_kdeglobals(&kwrite, "DefaultDarkLookAndFeel", palette.scuro)?;
        scrivi_kdeglobals(&kwrite, "AutomaticLookAndFeel", "true")?;
        ora_locale().is_some_and(|ora| (7..19).contains(&ora))
    } else {
        variante == "chiaro"
    };
    let (tema, immagini) = if chiaro {
        (palette.chiaro, "images")
    } else {
        (palette.scuro, "images_dark")
    };

    esegui_comando(Command::new(apply).args(["-a", tema]))?;
    if !automatico {
        scrivi_kdeglobals(&kwrite, "AutomaticLookAndFeel", "false")?;
    }
    let uri = format!(
        "file:///usr/share/wallpapers/{}/contents/{immagini}/3840x2160.png",
        palette.sfondi
    );
    for chiave in ["Image", "PreviewImage"] {
        esegui_comando(
            Command::new(&kwrite)
                .args(["--file", "kscreenlockerrc"])
                .args(["--group", "Greeter", "--group", "Wallpaper"])
                .args(["--group", "org.kde.image", "--group", "General"])
                .args(["--key", chiave, &uri]),
        )?;
    }
    Ok(())
}

fn ora_locale() -> Option<u8> {
    let ora = match env::var_os("TUMAS_ORA") {
        Some(ora) => ora.into_string().ok()?,
        None => {
            let output = Command::new("date").arg("+%H").output().ok()?;
            if !output.status.success() {
                return None;
            }
            String::from_utf8(output.stdout).ok()?.trim().to_owned()
        }
    };
    if !ora.bytes().all(|carattere| carattere.is_ascii_digit()) {
        return None;
    }
    ora.parse().ok().filter(|&ora| ora < 24)
}

fn scrivi_kdeglobals(comando: &OsStr, chiave: &str, valore: &str) -> Result<()> {
    esegui_comando(
        Command::new(comando)
            .args(["--file", "kdeglobals", "--group", "KDE"])
            .args(["--key", chiave, valore]),
    )
}

fn esegui_comando(comando: &mut Command) -> Result<()> {
    let risultato = comando.output();
    let nome = comando.get_program().to_string_lossy();
    let output =
        risultato.map_err(|errore| anyhow::anyhow!("Impossibile eseguire {nome}: {errore}"))?;
    match output.status.code() {
        Some(0) => Ok(()),
        Some(codice) => bail!("Il comando {nome} è fallito con codice {codice}."),
        None => bail!("Il comando {nome} è stato interrotto."),
    }
}
