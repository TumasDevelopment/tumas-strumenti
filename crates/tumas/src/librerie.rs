use std::process::ExitCode;

use anyhow::{Result, bail};
use clap::Subcommand;
use serde::Serialize;
use servizio::librerie::{GRUPPI, Gruppo};

use crate::{
    MODELLO_AIUTO,
    lingua::{testo, testo_statico},
    stato,
    tumasd::{ClientDbus, ClientTumasd, esegui_operazione, esegui_operazione_con_consiglio},
};

#[derive(Subcommand)]
pub(crate) enum Comando {
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas libs list [--json]"
    )]
    /// Elenca i gruppi di librerie disponibili
    List {
        /// Stampa l'elenco in formato JSON
        #[arg(long, help_heading = "Opzioni")]
        json: bool,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas libs install GROUP..."
    )]
    /// Installa uno o più gruppi di librerie
    Install {
        #[arg(value_name = "GROUP", hide = true)]
        gruppi: Vec<String>,
    },
    #[command(
        disable_help_flag = true,
        help_template = MODELLO_AIUTO,
        override_usage = "tumas libs remove GROUP..."
    )]
    /// Rimuove uno o più gruppi di librerie
    Remove {
        #[arg(value_name = "GROUP", hide = true)]
        gruppi: Vec<String>,
    },
}

pub(crate) fn esegui(comando: Option<Comando>) -> Result<ExitCode> {
    match comando.unwrap_or(Comando::List { json: false }) {
        Comando::List { json } => elenca(json)?,
        Comando::Install { gruppi } => {
            crate::stampa_esito(esegui_installa_librerie(
                &mut ClientDbus::default(),
                &gruppi,
            ))?;
        }
        Comando::Remove { gruppi } => {
            crate::stampa_esito(esegui_rimuovi_librerie(&mut ClientDbus::default(), &gruppi))?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[derive(Serialize)]
struct RiepilogoGruppo {
    nome: &'static str,
    descrizione: &'static str,
    dimensione_mb: Option<u32>,
    stato: StatoGruppo,
    pacchetti: &'static [&'static str],
}

fn elenca(json: bool) -> Result<()> {
    use std::borrow::Cow;

    let stato = stato::leggi()?;
    let avviata = stato.avviata()?;
    let prossima = stato.prossima().unwrap_or(avviata);
    let gruppi = GRUPPI.map(|gruppo| {
        let (descrizione, dimensione_mb) = metadati(gruppo.nome);
        RiepilogoGruppo {
            nome: gruppo.nome,
            descrizione,
            dimensione_mb,
            stato: StatoGruppo::calcola(&gruppo, avviata.richiesti(), prossima.richiesti()),
            pacchetti: gruppo.pacchetti,
        }
    });
    if json {
        println!("{}", serde_json::to_string_pretty(&gruppi)?);
        return Ok(());
    }

    let intestazione = [
        testo_statico!("GRUPPO", "GROUP"),
        testo_statico!("DESCRIZIONE", "DESCRIPTION"),
        testo_statico!("DIMENSIONE", "SIZE"),
        testo_statico!("STATO", "STATUS"),
    ];
    let mut righe = vec![intestazione.map(Cow::Borrowed)];

    let mut serve_riavvio = false;
    for gruppo in gruppi {
        let dimensione = gruppo
            .dimensione_mb
            .map(|mb| testo!("circa {mb} MB", "about {mb} MB", mb = mb));
        serve_riavvio |= matches!(gruppo.stato, StatoGruppo::Pronto | StatoGruppo::Tolto);
        righe.push([
            Cow::Borrowed(gruppo.nome),
            Cow::Borrowed(gruppo.descrizione),
            Cow::Owned(dimensione.unwrap_or_default()),
            Cow::Borrowed(gruppo.stato.testo()),
        ]);
    }

    let mut larghezze = [0; 4];
    for riga in &righe {
        for (larghezza, cella) in larghezze.iter_mut().zip(riga) {
            *larghezza = (*larghezza).max(cella.chars().count());
        }
    }
    let [
        larghezza_gruppo,
        larghezza_descrizione,
        larghezza_dimensione,
        _,
    ] = larghezze;
    for [gruppo, descrizione, dimensione, stato] in righe {
        println!(
            "{gruppo:larghezza_gruppo$}  {descrizione:larghezza_descrizione$}  {dimensione:larghezza_dimensione$}  {stato}"
        );
    }

    println!(
        "{}",
        testo_statico!(
            "Per installare un gruppo di librerie: tumas libs install GRUPPO",
            "To install a library group: tumas libs install GROUP"
        )
    );
    if serve_riavvio {
        println!(
            "{}",
            testo_statico!(
                "Alcune modifiche saranno attive dopo il riavvio.",
                "Some changes will take effect after the reboot."
            )
        );
    }
    Ok(())
}

fn metadati(gruppo: &str) -> (&'static str, Option<u32>) {
    match gruppo {
        "compat" => (
            testo_statico!(
                "Librerie per AppImage e programmi Linux meno recenti",
                "Libraries for AppImage and older Linux programs"
            ),
            None,
        ),
        "python" => (
            testo_statico!(
                "Strumenti per installare programmi Python",
                "Tools to install Python programs"
            ),
            None,
        ),
        "java" => ("Java 25", None),
        "dotnet" => (
            testo_statico!(".NET 10 per programmi Linux", ".NET 10 for Linux programs"),
            Some(80),
        ),
        "opencl" => (
            testo_statico!(
                "Calcolo sulla scheda grafica con OpenCL",
                "Graphics card computing with OpenCL"
            ),
            Some(270),
        ),
        "gtk2" => (testo_statico!("Programmi GTK 2", "GTK 2 programs"), None),
        "qt5" => (testo_statico!("Programmi Qt 5", "Qt 5 programs"), Some(180)),
        "windows" => (
            testo_statico!(
                "Componenti aggiuntivi per i programmi Windows",
                "Extra components for Windows programs"
            ),
            None,
        ),
        _ => unreachable!("Metadati mancanti per {gruppo}"),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
enum StatoGruppo {
    Installato,
    Pronto,
    Tolto,
    NonInstallato,
    Parziale,
}

impl StatoGruppo {
    fn calcola(gruppo: &Gruppo, avviata: &[String], prossima: &[String]) -> Self {
        let conta = |richiesti: &[String]| {
            gruppo
                .pacchetti
                .iter()
                .filter(|&&pacchetto| richiesti.iter().any(|richiesto| richiesto == pacchetto))
                .count()
        };
        let totale = gruppo.pacchetti.len();
        match (conta(avviata), conta(prossima)) {
            (0, 0) => Self::NonInstallato,
            (avviati, prossimi) if avviati == totale && prossimi == totale => Self::Installato,
            (0, prossimi) if prossimi == totale => Self::Pronto,
            (avviati, 0) if avviati == totale => Self::Tolto,
            _ => Self::Parziale,
        }
    }

    fn testo(&self) -> &'static str {
        match self {
            Self::Installato => testo_statico!("installato", "installed"),
            Self::Pronto => testo_statico!("pronto, serve un riavvio", "ready, reboot needed"),
            Self::Tolto => {
                testo_statico!("tolto al prossimo riavvio", "removed at the next reboot")
            }
            Self::NonInstallato => testo_statico!("non installato", "not installed"),
            Self::Parziale => testo_statico!("installato in parte", "partly installed"),
        }
    }
}

fn valida_gruppi(nomi: &[String]) -> Result<Vec<&'static Gruppo>> {
    let errore = if nomi.is_empty() {
        Some(testo!(
            "Indica almeno un gruppo di librerie.",
            "Name at least one library group."
        ))
    } else {
        nomi.iter()
            .find(|nome| !GRUPPI.iter().any(|gruppo| gruppo.nome == *nome))
            .map(|nome| {
                testo!(
                    "Gruppo di librerie sconosciuto: «{nome}».",
                    r#"Unknown library group: "{nome}"."#,
                    nome = nome
                )
            })
    };
    if let Some(errore) = errore {
        let validi = GRUPPI
            .iter()
            .map(|gruppo| gruppo.nome)
            .collect::<Vec<_>>()
            .join(", ");
        let elenco = testo!(
            "Gruppi di librerie validi: {validi}.",
            "Valid library groups: {validi}.",
            validi = validi
        );
        bail!("{errore}\n{elenco}");
    }

    Ok(GRUPPI
        .iter()
        .filter(|gruppo| nomi.iter().any(|nome| gruppo.nome == nome))
        .collect())
}

fn messaggio_pacchetti(gruppi: &[&Gruppo]) -> String {
    let elenco = gruppi
        .iter()
        .flat_map(|gruppo| gruppo.pacchetti.iter().copied())
        .collect::<Vec<_>>()
        .join(", ");
    testo!(
        "Pacchetti richiesti: {elenco}",
        "Requested packages: {elenco}",
        elenco = elenco
    )
}

pub(crate) fn esegui_installa_librerie(
    client: &mut impl ClientTumasd,
    gruppi: &[String],
) -> Result<&'static str> {
    let gruppi = valida_gruppi(gruppi)?;
    println!("{}", messaggio_pacchetti(&gruppi));
    println!(
        "{}",
        testo_statico!(
            "Lo scaricamento può durare alcuni minuti.",
            "The download may take a few minutes."
        )
    );
    let nomi: Vec<_> = gruppi.iter().map(|gruppo| gruppo.nome).collect();
    esegui_operazione_con_consiglio(
        client,
        "installazione delle librerie",
        |client| client.installa_librerie(&nomi),
        testo_statico!(
            "Librerie pronte. Saranno disponibili dal prossimo riavvio.",
            "Libraries ready. They will be available after the next reboot."
        ),
        Some(testo_statico!(
            "Se il problema continua, esegui «tumas update», riavvia il PC e riprova.",
            r#"If the problem continues, run "tumas update", reboot the PC and try again."#
        )),
    )
}

pub(crate) fn esegui_rimuovi_librerie(
    client: &mut impl ClientTumasd,
    gruppi: &[String],
) -> Result<&'static str> {
    let gruppi = valida_gruppi(gruppi)?;
    println!("{}", messaggio_pacchetti(&gruppi));
    let nomi: Vec<_> = gruppi.iter().map(|gruppo| gruppo.nome).collect();
    esegui_operazione(
        client,
        "rimozione delle librerie",
        |client| client.rimuovi_librerie(&nomi),
        testo_statico!(
            "Librerie tolte. La modifica sarà attiva dal prossimo riavvio.",
            "Libraries removed. The change will take effect after the next reboot."
        ),
    )
}

#[cfg(test)]
mod prove {
    use crate::lingua::{Lingua, forza_lingua};

    use super::*;

    #[test]
    fn tutti_i_gruppi_hanno_una_descrizione_e_le_dimensioni_previste() {
        for lingua in [Lingua::Italiano, Lingua::Inglese] {
            forza_lingua(Some(lingua));
            for gruppo in &GRUPPI {
                let (descrizione, dimensione) = metadati(gruppo.nome);
                assert!(!descrizione.is_empty());
                let attesa = match gruppo.nome {
                    "dotnet" => Some(80),
                    "opencl" => Some(270),
                    "qt5" => Some(180),
                    _ => None,
                };
                assert_eq!(dimensione, attesa, "{}", gruppo.nome);
            }
        }
        forza_lingua(None);
    }

    #[test]
    fn valida_e_ordina_i_gruppi_e_localizza_la_riga_dei_pacchetti() {
        let gruppi = valida_gruppi(&["windows", "compat", "windows"].map(String::from)).unwrap();
        let nomi: Vec<_> = gruppi.iter().map(|gruppo| gruppo.nome).collect();
        assert_eq!(nomi, ["compat", "windows"]);
        for (lingua, prefisso) in [
            (Lingua::Italiano, "Pacchetti richiesti"),
            (Lingua::Inglese, "Requested packages"),
        ] {
            forza_lingua(Some(lingua));
            assert_eq!(
                messaggio_pacchetti(&gruppi),
                format!(
                    "{prefisso}: fuse, fuse-libs, libxcrypt-compat, ncurses-compat-libs, libnsl, winetricks, cabextract"
                )
            );
            assert!(valida_gruppi(&[]).is_err());
            for nome in [
                "--opzione",
                "foo",
                "/percorso",
                "http://esempio.invalid",
                "gtk2 ",
                "winetricks",
            ] {
                assert!(valida_gruppi(&["compat".into(), nome.into()]).is_err());
            }
        }
        forza_lingua(None);
    }
}
