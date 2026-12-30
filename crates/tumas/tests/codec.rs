#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{self, Command, Output},
};

const RIGA_CISCO: &str = "OpenH264 Video Codec provided by Cisco Systems, Inc.";
const NOME_SCRIPT: &str = "tumas openh264";
const VERSIONE: &str = "2.6.0-3.fc45";

const SCRIPT: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    printf '%s\n' "$@"
} >> "$TUMAS_REGISTRO_OPENH264"

case "$1" in
    status)
        if [ "${TUMAS_STATUS_TESTO+x}" = x ]; then
            printf '%s' "$TUMAS_STATUS_TESTO"
        else
            printf 'stato=%s\nversione=%s\n' "${TUMAS_STATO:-attivo}" "${TUMAS_VERSIONE-2.6.0-3.fc45}"
        fi
        if [ -n "$TUMAS_STATUS_ERRORE" ]; then
            printf '%s\n' "$TUMAS_STATUS_ERRORE" >&2
        fi
        exit "${TUMAS_STATUS_USCITA:-0}"
        ;;
    enable|disable)
        printf '%s\n' 'output del componente'
        if [ -n "$TUMAS_AZIONE_ERRORE" ]; then
            printf '%s\n' "$TUMAS_AZIONE_ERRORE" >&2
        fi
        exit "${TUMAS_AZIONE_USCITA:-0}"
        ;;
    license)
        printf 'Testo della licenza\n\377  '
        printf 'Testo su stderr\376  ' >&2
        exit "${TUMAS_LICENSE_USCITA:-0}"
        ;;
    *) exit 2 ;;
esac
"#;

const PKEXEC: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    printf '%s\n' "$@"
} >> "$TUMAS_REGISTRO_PKEXEC"

if [ "$TUMAS_PKEXEC_ESEGUI" = 1 ]; then
    exec "$@"
fi
exit "${TUMAS_PKEXEC_USCITA:-0}"
"#;

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-codec-{}-{nome}", process::id()));
        fs::create_dir(&cartella).unwrap();
        let prova = Self(cartella);
        for (nome, contenuto) in [(NOME_SCRIPT, SCRIPT), ("pkexec", PKEXEC)] {
            let percorso = prova.0.join(nome);
            fs::write(&percorso, contenuto).unwrap();
            fs::set_permissions(percorso, fs::Permissions::from_mode(0o700)).unwrap();
        }
        prova
    }

    fn registro(&self, nome: &str) -> PathBuf {
        self.0.join(format!("argomenti-{nome}"))
    }

    fn tumas(&self, lingua: &str, argomenti: &[&str]) -> Command {
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .env_clear()
            .env("TUMAS_LINGUA", lingua)
            .env("TUMAS_OPENH264", self.0.join(NOME_SCRIPT))
            .env("TUMAS_PKEXEC", self.0.join("pkexec"))
            .env("TUMAS_REGISTRO_OPENH264", self.registro("openh264"))
            .env("TUMAS_REGISTRO_PKEXEC", self.registro("pkexec"))
            .arg("codec")
            .args(argomenti);
        comando
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn verifica(output: Output, codice: i32, stdout: impl AsRef<[u8]>, stderr: impl AsRef<[u8]>) {
    assert_eq!(output.status.code(), Some(codice), "{output:?}");
    assert_eq!(output.stdout, stdout.as_ref(), "{output:?}");
    assert_eq!(output.stderr, stderr.as_ref(), "{output:?}");
}

#[test]
fn mostra_gli_stati_nelle_due_lingue() {
    let prova = Prova::nuova("stati");
    for (stato, italiano, inglese) in [
        (
            "attivo",
            ("attivo", "Per disattivarlo: tumas codec disable"),
            ("enabled", "To disable it: tumas codec disable"),
        ),
        (
            "disattivato",
            ("disattivato", "Per attivarlo: tumas codec enable"),
            ("disabled", "To enable it: tumas codec enable"),
        ),
        (
            "da-scaricare",
            (
                "da scaricare",
                "Si scarica da solo appena c'è la rete, oppure subito con tumas codec enable.",
            ),
            (
                "to download",
                "It downloads automatically as soon as the network is available, or right away with tumas codec enable.",
            ),
        ),
    ] {
        for (lingua, (etichetta, suggerimento), versione_label) in
            [("it", italiano, "Versione"), ("en", inglese, "Version")]
        {
            for versione in ["", VERSIONE] {
                let output = prova
                    .tumas(lingua, &["status"])
                    .env("TUMAS_STATO", stato)
                    .env("TUMAS_VERSIONE", versione)
                    .output()
                    .unwrap();
                let mut atteso = format!("H.264 (OpenH264): {etichetta}\n");
                if !versione.is_empty() {
                    atteso.push_str(&format!("{versione_label}: {versione}\n"));
                }
                atteso.push_str(&format!("{RIGA_CISCO}\n{suggerimento}\n"));
                verifica(output, 0, atteso, "");
            }
        }
    }
    assert!(!prova.registro("pkexec").exists());
}

#[test]
fn mostra_gli_stati_json_nelle_due_lingue() {
    let prova = Prova::nuova("stati-json");
    for stato in ["attivo", "disattivato", "da-scaricare"] {
        for (riga_versione, versione) in [
            (format!("versione={VERSIONE}\n"), format!("\"{VERSIONE}\"")),
            ("versione= \n".into(), "null".into()),
            (String::new(), "null".into()),
        ] {
            let risposta = format!("stato={stato}\n{riga_versione}");
            let atteso = format!(
                "{{\n  \"stato\": \"{stato}\",\n  \"versione\": {versione},\n  \"attribuzione\": \"{RIGA_CISCO}\"\n}}\n"
            );
            for lingua in ["it", "en"] {
                let output = prova
                    .tumas(lingua, &["status", "--json"])
                    .env("TUMAS_STATUS_TESTO", &risposta)
                    .output()
                    .unwrap();
                verifica(output, 0, &atteso, "");
            }
        }
    }
}

#[test]
fn gli_errori_di_status_json_lasciano_stdout_vuoto() {
    let prova = Prova::nuova("errori-json");
    for lingua in ["it", "en"] {
        for caso in ["uscita", "risposta", "mancante"] {
            let esegui = |argomenti: &[&str]| {
                let mut comando = prova.tumas(lingua, argomenti);
                match caso {
                    "uscita" => comando.env("TUMAS_STATUS_USCITA", "4"),
                    "risposta" => comando.env("TUMAS_STATUS_TESTO", "stato=strano\n"),
                    _ => comando.env("TUMAS_OPENH264", prova.0.join("inesistente")),
                };
                comando.output().unwrap()
            };
            let testo = esegui(&["status"]);
            assert!(!testo.stderr.is_empty());
            verifica(esegui(&["status", "--json"]), 1, "", testo.stderr);
        }
    }
}

#[test]
fn usa_status_senza_sottocomando() {
    let prova = Prova::nuova("predefinito");
    let risposta = "stato=strano\nversione=vecchia\nriga libera\naltro=valore\n stato = attivo \n versione = nuova=2 \n";
    let atteso = format!(
        "H.264 (OpenH264): attivo\nVersione: nuova=2\n{RIGA_CISCO}\nPer disattivarlo: tumas codec disable\n"
    );
    for argomenti in [&["status"][..], &[]] {
        let output = prova
            .tumas("it", argomenti)
            .env("TUMAS_STATUS_TESTO", risposta)
            .output()
            .unwrap();
        verifica(output, 0, &atteso, "");
    }
}

#[test]
fn segnala_le_risposte_non_riconosciute() {
    let prova = Prova::nuova("risposta");
    for risposta in ["stato=strano\nversione=\n", "versione=2.6.0\n"] {
        let testo = risposta.trim();
        for (lingua, atteso) in [
            (
                "it",
                format!("Risposta di tumas-openh264 non riconosciuta: «{testo}».\n"),
            ),
            (
                "en",
                format!("Unrecognized response from tumas-openh264: \"{testo}\".\n"),
            ),
        ] {
            let output = prova
                .tumas(lingua, &["status"])
                .env("TUMAS_STATUS_TESTO", risposta)
                .output()
                .unwrap();
            verifica(output, 1, "", atteso);
        }
    }
}

#[test]
fn segnala_il_componente_mancante_prima_di_pkexec() {
    let prova = Prova::nuova("mancante");
    for comando in ["status", "enable", "disable", "license"] {
        for (lingua, atteso) in [
            (
                "it",
                "Questa versione di Tumas OS non ha ancora il componente del codec H.264. Aggiorna il sistema con «tumas update».\n",
            ),
            (
                "en",
                "This version of Tumas OS does not have the H.264 codec component yet. Update the system with \"tumas update\".\n",
            ),
        ] {
            let output = prova
                .tumas(lingua, &[comando])
                .env("TUMAS_OPENH264", prova.0.join("inesistente"))
                .output()
                .unwrap();
            verifica(output, 1, "", atteso);
        }
    }
    assert!(!prova.registro("pkexec").exists());
    assert!(!prova.registro("openh264").exists());
}

#[test]
fn attiva_con_pkexec_e_stampa_l_attribuzione_prima_della_conferma() {
    let prova = Prova::nuova("attiva");
    for (lingua, conferma) in [
        (
            "it",
            "Codec H.264 attivato. Riavvia il browser e i programmi video aperti.",
        ),
        (
            "en",
            "H.264 codec enabled. Restart the browser and the open video programs.",
        ),
    ] {
        let output = prova
            .tumas(lingua, &["enable"])
            .env("TUMAS_PKEXEC_ESEGUI", "1")
            .output()
            .unwrap();
        verifica(output, 0, format!("{RIGA_CISCO}\n{conferma}\n"), "");
    }
    let invocazione = format!("---\n{}\nenable\n", prova.0.join(NOME_SCRIPT).display());
    assert_eq!(
        fs::read_to_string(prova.registro("pkexec")).unwrap(),
        invocazione.repeat(2)
    );
    assert_eq!(
        fs::read_to_string(prova.registro("openh264")).unwrap(),
        "---\nenable\n---\nenable\n"
    );
}

#[test]
fn segnala_il_rifiuto_di_pkexec() {
    let prova = Prova::nuova("rifiuto");
    for codice in ["126", "127"] {
        for (lingua, errore) in [
            ("it", "Autorizzazione non concessa.\n"),
            ("en", "Authorization not granted.\n"),
        ] {
            let output = prova
                .tumas(lingua, &["enable"])
                .env("TUMAS_PKEXEC_USCITA", codice)
                .output()
                .unwrap();
            verifica(output, 1, format!("{RIGA_CISCO}\n"), errore);
        }
    }
    assert!(!prova.registro("openh264").exists());
}

#[test]
fn segnala_il_motivo_del_fallimento_di_enable() {
    let prova = Prova::nuova("errore-attiva");
    let output = prova
        .tumas("it", &["enable"])
        .env("TUMAS_PKEXEC_ESEGUI", "1")
        .env("TUMAS_AZIONE_ERRORE", "  download fallito  ")
        .env("TUMAS_AZIONE_USCITA", "4")
        .output()
        .unwrap();
    verifica(
        output,
        1,
        format!("{RIGA_CISCO}\n"),
        "Impossibile attivare il codec H.264: download fallito\n",
    );
}

#[test]
fn disattiva_con_pkexec_e_segnala_le_uscite_non_riuscite() {
    let prova = Prova::nuova("disattiva");
    for (lingua, uscita, codice, stdout, stderr) in [
        ("it", "0", 0, "Codec H.264 disattivato.\n", ""),
        (
            "en",
            "5",
            1,
            "",
            "Cannot disable the H.264 codec: tumas-openh264 exited with code 5.\n",
        ),
    ] {
        let output = prova
            .tumas(lingua, &["disable"])
            .env("TUMAS_PKEXEC_ESEGUI", "1")
            .env("TUMAS_AZIONE_USCITA", uscita)
            .output()
            .unwrap();
        verifica(output, codice, stdout, stderr);
    }
    assert_eq!(
        fs::read_to_string(prova.registro("openh264")).unwrap(),
        "---\ndisable\n---\ndisable\n"
    );
}

#[test]
fn inoltra_la_licenza_byte_per_byte_anche_in_caso_di_errore() {
    let prova = Prova::nuova("licenza");
    for (uscita_script, uscita_tumas) in [("0", 0), ("3", 1)] {
        let output = prova
            .tumas("it", &["license"])
            .env("TUMAS_LICENSE_USCITA", uscita_script)
            .output()
            .unwrap();
        verifica(
            output,
            uscita_tumas,
            b"Testo della licenza\n\xff  ",
            b"Testo su stderr\xfe  ",
        );
    }
    assert!(!prova.registro("pkexec").exists());
}

#[test]
fn mostra_l_aiuto_del_codec_nelle_due_lingue() {
    let prova = Prova::nuova("aiuto");
    let sottocomandi = [
        (
            "status",
            "Mostra lo stato del codec H.264",
            "Show the H.264 codec status",
        ),
        ("enable", "Attiva il codec H.264", "Enable the H.264 codec"),
        (
            "disable",
            "Disattiva il codec H.264",
            "Disable the H.264 codec",
        ),
        (
            "license",
            "Mostra la licenza del codec H.264",
            "Show the H.264 codec license",
        ),
    ];
    for (lingua, uso, comandi, descrizione) in [
        (
            "it",
            "Uso",
            "Comandi",
            "Gestisce il codec H.264 (OpenH264) del sistema",
        ),
        (
            "en",
            "Usage",
            "Commands",
            "Manage the system H.264 (OpenH264) codec",
        ),
    ] {
        let verifica_aiuto = |argomenti: &[&str], descrizione: &str, comando: &str| {
            let output = prova.tumas(lingua, argomenti).output().unwrap();
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            assert!(output.stderr.is_empty());
            let aiuto = String::from_utf8(output.stdout).unwrap();
            assert!(
                aiuto.starts_with(&format!("{descrizione}\n\n{uso}: tumas {comando}\n")),
                "{aiuto}"
            );
            aiuto
        };
        let aiuto = verifica_aiuto(&["-h"], descrizione, "codec [COMMAND]");
        assert!(aiuto.contains(&format!("{comandi}:\n")), "{aiuto}");
        for (comando, italiano, inglese) in sottocomandi {
            let attesa = if lingua == "it" { italiano } else { inglese };
            assert!(
                aiuto.lines().any(|riga| {
                    riga.trim_start()
                        .strip_prefix(comando)
                        .is_some_and(|testo| testo.trim_start() == attesa)
                }),
                "{aiuto}"
            );
            let opzioni = if comando == "status" { " [--json]" } else { "" };
            let aiuto = verifica_aiuto(
                &[comando, "-h"],
                attesa,
                &format!("codec {comando}{opzioni}"),
            );
            if comando == "status" {
                let descrizione_json = if lingua == "it" {
                    "Stampa il riepilogo in formato JSON"
                } else {
                    "Print the summary as JSON"
                };
                assert!(aiuto.contains(descrizione_json), "{aiuto}");
            }
        }
    }
}
