use std::{fs, path::Path};

fn leggi_file_repository(percorso: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(percorso);
    fs::read_to_string(&file)
        .unwrap_or_else(|errore| panic!("Impossibile leggere {}: {errore}", file.display()))
}

fn verifica_righe(testo: &str, righe: &[&str]) {
    for riga in righe {
        assert!(
            testo.lines().any(|presente| presente.trim() == *riga),
            "Riga mancante: {riga}"
        );
    }
}

fn sezione_deny<'a>(config: &'a str, intestazione: &str) -> &'a str {
    let (_, sezione) = config
        .split_once(intestazione)
        .unwrap_or_else(|| panic!("Sezione mancante: {intestazione}"));
    sezione
        .split_once("\n[")
        .map_or(sezione, |(contenuto, _)| contenuto)
}

#[test]
fn workflow_ci_su_main() {
    let workflow = leggi_file_repository(".github/workflows/ci.yml");
    for blocco in [
        "\non:\n  push:\n    branches: [main]\n  pull_request:\n    branches: [main]\n",
        "\npermissions:\n  contents: read\n",
    ] {
        assert!(workflow.contains(blocco), "Blocco mancante:{blocco}");
    }
    verifica_righe(
        &workflow,
        &[
            "name: CI",
            "runs-on: ubuntu-26.04",
            "rustup toolchain install 1.100.0 --profile minimal --component rustfmt,clippy",
            "rustup default 1.100.0",
            "- run: cargo fmt --check",
            "- run: cargo clippy --all-targets -- -D warnings",
            "- run: cargo test --locked",
            "- run: cargo deny check",
        ],
    );
    let mut installazioni = workflow
        .lines()
        .map(str::trim)
        .filter(|riga| riga.starts_with("- run: cargo install cargo-deny"));
    let versione = installazioni
        .next()
        .and_then(|riga| riga.strip_prefix("- run: cargo install cargo-deny --locked --version "));
    assert!(versione.is_some_and(|versione| !versione.is_empty()));
    assert!(installazioni.next().is_none());
    let workflow = workflow.to_ascii_lowercase();
    for vietato in [
        "continue-on-error",
        "secrets.",
        "publish",
        "git push",
        "gh release",
        "upload-artifact",
        "deploy",
    ] {
        assert!(!workflow.contains(vietato), "Voce vietata: {vietato}");
    }
}

#[test]
fn cargo_deny_controlla_avvisi_licenze_e_fonti() {
    let config = leggi_file_repository("deny.toml");
    verifica_righe(
        sezione_deny(&config, "[advisories]"),
        &["version = 2", r#"yanked = "deny""#],
    );
    verifica_righe(
        sezione_deny(&config, "[licenses]"),
        &[
            "version = 2",
            "allow = [",
            r#""MIT","#,
            r#""MIT-0","#,
            r#""Apache-2.0","#,
            r#""Apache-2.0 WITH LLVM-exception","#,
            r#""BSD-2-Clause","#,
            r#""BSD-3-Clause","#,
            r#""ISC","#,
            r#""Unicode-3.0","#,
            r#""Unicode-DFS-2016","#,
            r#""Zlib","#,
            r#""BSL-1.0","#,
            r#""Unlicense","#,
        ],
    );
    verifica_righe(
        sezione_deny(&config, "[sources]"),
        &[
            r#"unknown-registry = "deny""#,
            r#"unknown-git = "deny""#,
            r#"allow-registry = ["https://github.com/rust-lang/crates.io-index"]"#,
        ],
    );
}
