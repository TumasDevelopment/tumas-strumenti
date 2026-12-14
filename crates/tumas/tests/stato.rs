#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{self, Command, Output},
};

struct Prova(PathBuf, &'static str);

impl Prova {
    fn nuova(nome: &str) -> Self {
        Self::in_lingua(nome, "it")
    }

    fn in_lingua(nome: &str, lingua: &'static str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-stato-{}-{nome}", process::id()));
        fs::create_dir(&cartella).unwrap();
        Self(cartella, lingua)
    }

    fn esegui(&self, script: Option<&str>, file: &str, opzioni: &[&str]) -> Output {
        let comando = self.0.join("rpm-ostree");
        let argomenti = self.0.join("argomenti");
        if let Some(script) = script {
            fs::write(
                &comando,
                format!(
                    "#!/bin/sh\n[ \"$#\" -eq 2 ] && [ \"$1\" = status ] && [ \"$2\" = --json ] || exit 2\n\
                     printf '%s\\n' \"$*\" > \"$TUMAS_ARGOMENTI\"\n{script}\n"
                ),
            )
            .unwrap();
            fs::set_permissions(&comando, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let dati = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dati");
        let output = Command::new(env!("CARGO_BIN_EXE_tumas"))
            .arg("status")
            .args(opzioni)
            .env("TUMAS_LINGUA", self.1)
            .env("TUMAS_RPM_OSTREE", comando)
            .env("TUMAS_STATO_PROVA", dati.join(file))
            .env("TUMAS_ARGOMENTI", &argomenti)
            .output()
            .unwrap();
        if script.is_some() {
            assert_eq!(fs::read_to_string(&argomenti).unwrap(), "status --json\n");
            fs::remove_file(argomenti).unwrap();
        }
        output
    }

    fn da_file(&self, file: &str, opzioni: &[&str]) -> Output {
        self.esegui(Some("cat \"$TUMAS_STATO_PROVA\""), file, opzioni)
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const IMMAGINE: &str = "ostree-image-signed:docker://quay.io/tumas/os:stable";

fn verifica_uscita(output: Output, attesa: &str) {
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), attesa);
    assert!(output.stderr.is_empty());
}

fn verifica_errore(output: Output) -> String {
    assert!(matches!(output.status.code(), Some(codice) if codice != 0));
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

fn testo_atteso(immagine: &str, digest: &str, aggiornamento: &str, rollback: &str) -> String {
    format!(
        "Immagine avviata: {immagine}\n\
         Versione: 45.1\n\
         Digest: {digest}\n\
         Aggiornamento pronto per il prossimo avvio: {aggiornamento}\n\
         Ritorno alla versione precedente: {rollback}\n"
    )
}

fn testo_atteso_inglese(
    immagine: &str,
    versione: &str,
    digest: &str,
    aggiornamento: &str,
    rollback: &str,
) -> String {
    format!(
        "Booted image: {immagine}\n\
         Version: {versione}\n\
         Digest: {digest}\n\
         Update ready for the next boot: {aggiornamento}\n\
         Rollback to the previous version: {rollback}\n"
    )
}

#[test]
fn mostra_lo_stato_in_inglese() {
    let prova = Prova::in_lingua("inglese", "en");
    let file = "stato-senza-versione.json";
    verifica_uscita(
        prova.da_file(file, &[]),
        &testo_atteso_inglese(
            IMMAGINE,
            "unknown",
            "0123456789ab",
            "unknown (abcdef012345)",
            "not available",
        ),
    );
    verifica_uscita(
        prova.da_file("stato-rollback.json", &[]),
        &testo_atteso_inglese("tumas", "45.1", "abc123", "none", "available"),
    );

    let italiano = Prova::nuova("json-italiano").da_file(file, &["--json"]);
    verifica_uscita(
        prova.da_file(file, &["--json"]),
        &String::from_utf8(italiano.stdout).unwrap(),
    );
}

#[test]
fn segnala_in_inglese_l_assenza_dell_immagine_avviata() {
    let prova = Prova::in_lingua("senza-avviata-inglese", "en");
    let errore = verifica_errore(prova.da_file("stato-senza-avviata.json", &[]));
    assert_eq!(errore, "rpm-ostree does not report the booted image.\n");
}

#[test]
fn mostra_solo_immagine_avviata() {
    let prova = Prova::nuova("base");
    let file = "stato-base.json";
    verifica_uscita(
        prova.da_file(file, &[]),
        &testo_atteso(IMMAGINE, "0123456789ab", "nessuno", "non disponibile"),
    );
    verifica_uscita(
        prova.da_file(file, &["--json"]),
        &format!(
            r#"{{
  "avviata": {{
    "immagine": "{IMMAGINE}",
    "versione": "45.1",
    "digest": "0123456789ab"
  }},
  "aggiornamento": null,
  "rollback": false
}}
"#
        ),
    );
}

#[test]
fn mostra_aggiornamento_preparato() {
    let prova = Prova::nuova("aggiornamento");
    let file = "stato-aggiornamento.json";
    verifica_aggiornamento_con_checksum(&prova, file, IMMAGINE);
}

#[test]
fn usa_i_checksum_quando_i_digest_sono_vuoti() {
    let prova = Prova::nuova("digest-vuoto");
    verifica_aggiornamento_con_checksum(&prova, "stato-digest-vuoto.json", "tumas");
}

fn verifica_aggiornamento_con_checksum(prova: &Prova, file: &str, immagine: &str) {
    verifica_uscita(
        prova.da_file(file, &[]),
        &testo_atteso(
            immagine,
            "0123456789ab",
            "45.2 (abcdef012345)",
            "non disponibile",
        ),
    );
    verifica_uscita(
        prova.da_file(file, &["--json"]),
        &format!(
            r#"{{
  "avviata": {{
    "immagine": "{immagine}",
    "versione": "45.1",
    "digest": "0123456789ab"
  }},
  "aggiornamento": {{
    "versione": "45.2",
    "digest": "abcdef012345"
  }},
  "rollback": false
}}
"#
        ),
    );
}

#[test]
fn mostra_rollback_con_nome_sistema_e_checksum_corto() {
    let prova = Prova::nuova("rollback");
    let file = "stato-rollback.json";
    verifica_uscita(
        prova.da_file(file, &[]),
        &testo_atteso("tumas", "abc123", "nessuno", "disponibile"),
    );
    verifica_uscita(
        prova.da_file(file, &["--json"]),
        r#"{
  "avviata": {
    "immagine": "tumas",
    "versione": "45.1",
    "digest": "abc123"
  },
  "aggiornamento": null,
  "rollback": true
}
"#,
    );
}

#[test]
fn preferisce_i_digest_delle_immagini() {
    let prova = Prova::nuova("digest");
    let file = "stato-digest.json";
    verifica_uscita(
        prova.da_file(file, &[]),
        &testo_atteso(
            IMMAGINE,
            "1234567890ab",
            "45.2 (fedcba987654)",
            "non disponibile",
        ),
    );
    verifica_uscita(
        prova.da_file(file, &["--json"]),
        &format!(
            r#"{{
  "avviata": {{
    "immagine": "{IMMAGINE}",
    "versione": "45.1",
    "digest": "1234567890ab"
  }},
  "aggiornamento": {{
    "versione": "45.2",
    "digest": "fedcba987654"
  }},
  "rollback": false
}}
"#
        ),
    );
}

#[test]
fn mostra_versioni_sconosciute() {
    let prova = Prova::nuova("senza-versione");
    let file = "stato-senza-versione.json";
    verifica_uscita(
        prova.da_file(file, &[]),
        &format!(
            "Immagine avviata: {IMMAGINE}\n\
             Versione: sconosciuta\n\
             Digest: 0123456789ab\n\
             Aggiornamento pronto per il prossimo avvio: sconosciuta (abcdef012345)\n\
             Ritorno alla versione precedente: non disponibile\n"
        ),
    );
    verifica_uscita(
        prova.da_file(file, &["--json"]),
        &format!(
            r#"{{
  "avviata": {{
    "immagine": "{IMMAGINE}",
    "versione": "sconosciuta",
    "digest": "0123456789ab"
  }},
  "aggiornamento": {{
    "versione": "sconosciuta",
    "digest": "abcdef012345"
  }},
  "rollback": false
}}
"#
        ),
    );
}

#[test]
fn segnala_comando_mancante() {
    let prova = Prova::nuova("comando-mancante");
    let errore = verifica_errore(prova.esegui(None, "stato-base.json", &[]));
    assert!(errore.starts_with("rpm-ostree non trovato: "), "{errore}");
}

#[test]
fn segnala_uscita_non_riuscita() {
    let prova = Prova::nuova("uscita-non-riuscita");
    let errore = verifica_errore(prova.esegui(
        Some("printf '%s\\n' 'errore finto' >&2\nexit 1"),
        "stato-base.json",
        &[],
    ));
    assert_eq!(errore, "rpm-ostree status è fallito: errore finto\n");
}

#[test]
fn segnala_assenza_immagine_avviata() {
    let prova = Prova::nuova("senza-avviata");
    let errore = verifica_errore(prova.da_file("stato-senza-avviata.json", &[]));
    assert_eq!(errore, "rpm-ostree non riporta l'immagine avviata.\n");
}

#[test]
fn segnala_json_non_valido() {
    let prova = Prova::nuova("non-valido");
    let errore = verifica_errore(prova.da_file("stato-non-valido.json", &[]));
    assert!(errore.starts_with("output di rpm-ostree non valido: "));
}
