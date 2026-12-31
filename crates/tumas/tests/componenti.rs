#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::PathBuf,
    process::{self, Command, Output, Stdio},
};

use serde_json::{Value, json};

const ELENCO_IT: &str = "vcredist
  Nome: Microsoft Visual C++ v14 Redistributable (x64, x86)
  A cosa serve: programmi scritti con Visual C++ 2017 e successivi
  Dimensione: circa 26 MB
  Provenienza: Microsoft
  Licenza: https://aka.ms/VCRedistLicense

dotnet
  Nome: Microsoft .NET Desktop Runtime 10 (x64, x86)
  A cosa serve: programmi Windows che usano .NET 10
  Dimensione: circa 116 MB
  Provenienza: Microsoft
  Licenza: https://dotnet.microsoft.com/en-us/dotnet_library_license.htm
  Nota: Secondo la licenza, il software può raccogliere dati d'uso e inviarli a Microsoft.

Per installare un componente: tumas compat add COMPONENTE
";

const ELENCO_EN: &str = "vcredist
  Name: Microsoft Visual C++ v14 Redistributable (x64, x86)
  Purpose: programs written with Visual C++ 2017 and later
  Size: about 26 MB
  Source: Microsoft
  License: https://aka.ms/VCRedistLicense

dotnet
  Name: Microsoft .NET Desktop Runtime 10 (x64, x86)
  Purpose: Windows programs that use .NET 10
  Size: about 116 MB
  Source: Microsoft
  License: https://dotnet.microsoft.com/en-us/dotnet_library_license.htm
  Note: Under the license, the software may collect usage data and send it to Microsoft.

To install a component: tumas compat add COMPONENT
";

const CONSENSO_IT: &str = "vcredist
  Scarica: vcredist-x64.exe, vcredist-x86.exe
  Dimensione: circa 26 MB
  Provenienza: Microsoft
  Installa in: ~/.wine
  Licenza: https://aka.ms/VCRedistLicense
  Imposta Wine per preferire queste librerie alle proprie.

dotnet
  Scarica: dotnet-x64.exe, dotnet-x86.exe
  Dimensione: circa 116 MB
  Provenienza: Microsoft
  Installa in: ~/.wine
  Licenza: https://dotnet.microsoft.com/en-us/dotnet_library_license.htm
  Nota: Secondo la licenza, il software può raccogliere dati d'uso e inviarli a Microsoft.
  Imposta Wine per .NET e usa Liberation Sans al posto di Arial, se manca.

";

const CONSENSO_VC_EN: &str = "vcredist
  Downloads: vcredist-x64.exe, vcredist-x86.exe
  Size: about 26 MB
  Source: Microsoft
  Installs in: ~/.wine
  License: https://aka.ms/VCRedistLicense
  Sets Wine to prefer these libraries over its own.

";

const CONSENSO_DOTNET_EN: &str = "dotnet
  Downloads: dotnet-x64.exe, dotnet-x86.exe
  Size: about 116 MB
  Source: Microsoft
  Installs in: ~/.wine
  License: https://dotnet.microsoft.com/en-us/dotnet_library_license.htm
  Note: Under the license, the software may collect usage data and send it to Microsoft.
  Sets up Wine for .NET and uses Liberation Sans in place of Arial if it is missing.

";

const FINE_IT: &str = "Componenti installati. Chiudi e riapri i programmi Windows già aperti.\n";
const FINE_EN: &str =
    "Components installed. Close and reopen any Windows programs that are already running.\n";

const HOST_VC: &str = "https://download.visualstudio.microsoft.com/";
const HOST_DOTNET: &str = "https://builds.dotnet.microsoft.com/";
const RELEASE: &str =
    "https://builds.dotnet.microsoft.com/dotnet/release-metadata/10.0/releases.json";
const CURL: &str =
    "curl\t--disable\t--silent\t--show-error\t--fail\t--proto\t=https\t--connect-timeout\t30";
const BOTTLES: &str = "flatpak\tinfo\t--user\tcom.usebottles.bottles";
const FILE: [&str; 4] = [
    "vcredist-x64.exe",
    "vcredist-x86.exe",
    "dotnet-x64.exe",
    "dotnet-x86.exe",
];

const PROGRAMMI: &str = r#"#!/bin/sh
set -eu
programma=${0##*/}
{
    printf '%s' "$programma"
    printf '\t%s' "$@"
    printf '\n'
} >> "$PROVA/registro"
case "$programma" in
    wine)
        if [ "$1" = --version ]; then
            printf '%s\n' wine-11.23
            exit "${VERSIONE_USCITA-0}"
        fi
        if [ "${WINEDEBUG+x}" = x ]; then
            printf 'definita:%s\n' "$WINEDEBUG"
        else
            printf '%s\n' non-definita
        fi >> "$PROVA/ambiente"
        test "$(readlink "/proc/$$/fd/0")" = /dev/null || exit 99
        if [ "$1" = reg ]; then
            case "$2" in
                query)
                    printf '%s\n' 'stdout di reg query'
                    printf '%s\n' 'stderr di reg query' >&2
                    exit "${REG_QUERY_USCITA-1}"
                    ;;
                add)
                    printf '%s\n' 'stdout di reg add'
                    if [ "${WINE_STDERR-}" = 1 ]; then
                        printf '%s\n' "wine: created the configuration directory '/home/utente/.wine'" >&2
                    fi
                    if [ "${REG_ADD_FALLISCE-}" = "$5" ]; then
                        printf '%s\n' 'stderr di reg add' >&2
                        exit 43
                    fi
                    exit 0
                    ;;
                *) exit 98 ;;
            esac
        fi
        if [ "${WINE_STDERR-}" = 1 ]; then
            printf 'MESA-EGL: warning: DRI3 error (%s)\n' "${1##*/}" >&2
        fi
        if [ "${WINE_FIGLIO-}" = "${1##*/}" ]; then
            (
                for _ in $(seq 50); do
                    if [ -e "$PROVA/ferma-figlio" ]; then
                        exec touch "$PROVA/figlio-finito"
                    fi
                    sleep 0.1
                done
            ) </dev/null >/dev/null &
        fi
        if [ "${WINE_FALLISCE-}" = "${1##*/}" ]; then
            if [ "${WINE_STDERR-}" = 1 ]; then printf '\377\n' >&2; fi
            exit 42
        fi
        exit "${WINE_USCITA-0}"
        ;;
    flatpak)
        test "$2" = --user && test "${BOTTLES_INSTALLATO-}" = 1
        ;;
    curl)
        destinazione=
        while [ "$#" -gt 1 ]; do
            if [ "$1" = --output ]; then
                destinazione=$2
                shift
            fi
            shift
        done
        if [ "$destinazione" = /dev/null ]; then
            case "$1" in
                */vc_redist.x64.exe) printf '%s' "$VC_X64" ;;
                */vc_redist.x86.exe) printf '%s' "$VC_X86" ;;
                *) exit 98 ;;
            esac
            exit 0
        fi
        nome=${destinazione##*/}
        test "$(stat -c %a "${destinazione%/*}")" = 700 || exit 99
        if [ "${CURL_FALLISCE-}" = "$nome" ]; then
            printf '%s\n' 'curl: errore simulato' >&2
            exit 22
        fi
        if [ "${GRANDE-}" = "$nome" ]; then
            truncate -s 150M "$destinazione"
        elif [ "$nome" = releases.json ]; then
            cp "$PROVA/release.json" "$destinazione"
        else
            printf '%s' 'file finto' > "$destinazione"
        fi
        ;;
    sha256sum|sha512sum)
        if [ "${IMPRONTA_ASSENTE-}" = "${2##*/}" ]; then
            exit 0
        fi
        if [ "${IMPRONTA_FALLISCE-}" = "${2##*/}" ]; then
            exit 1
        fi
        if [ "${IMPRONTA_SBAGLIATA-}" = "${2##*/}" ]; then
            impronta=0
        elif [ "$programma" = sha256sum ]; then
            impronta=$SHA256
        else
            impronta=$SHA512
        fi
        printf '%s  %s\n' "$impronta" "$2"
        ;;
esac
"#;

fn indirizzo_vc(arch: &str) -> String {
    format!("{HOST_VC}download/{}/vc_redist.{arch}.exe", "a".repeat(64))
}

fn indirizzo_dotnet(arch: &str) -> String {
    format!(
        "{HOST_DOTNET}dotnet/WindowsDesktop/10.0.2/windowsdesktop-runtime-10.0.2-win-{arch}.exe"
    )
}

fn release_valida() -> Value {
    let file = ["x64", "x86"].map(|arch| {
        json!({
            "name": format!("windowsdesktop-runtime-win-{arch}.exe"),
            "url": indirizzo_dotnet(arch),
            "hash": "b".repeat(128)
        })
    });
    json!({
        "latest-release": "10.0.2",
        "releases": [
            {"release-version": "10.0.1", "windowsdesktop": {"files": []}},
            {"release-version": "10.0.2", "windowsdesktop": {"files": file}}
        ]
    })
}

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-componenti-{}-{nome}", process::id()));
        fs::DirBuilder::new().mode(0o700).create(&cartella).unwrap();
        let prova = Self(cartella);
        fs::create_dir(prova.0.join("tmp")).unwrap();
        for programma in ["wine", "curl", "flatpak", "sha256sum", "sha512sum"] {
            let file = prova.0.join(programma);
            fs::write(&file, PROGRAMMI).unwrap();
            fs::set_permissions(file, fs::Permissions::from_mode(0o700)).unwrap();
        }
        prova.release(&release_valida().to_string());
        prova
    }

    fn release(&self, dati: &str) {
        fs::write(self.0.join("release.json"), dati).unwrap();
    }

    fn comando(&self, argomenti: &[&str]) -> Command {
        let path = env::join_paths(
            std::iter::once(self.0.clone()).chain(env::split_paths(&env::var_os("PATH").unwrap())),
        )
        .unwrap();
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .args(["compat", "add"])
            .args(argomenti)
            .stdin(Stdio::piped())
            .env("PATH", path)
            .env("TMPDIR", self.0.join("tmp"))
            .env("PROVA", &self.0)
            .env("TUMAS_LINGUA", "it")
            .env_remove("WINEPREFIX")
            .env_remove("WINEDEBUG")
            .env("VC_X64", indirizzo_vc("x64"))
            .env("VC_X86", indirizzo_vc("x86"))
            .env("SHA256", "A".repeat(64))
            .env("SHA512", "B".repeat(128));
        for (programma, variabile) in [
            ("wine", "TUMAS_WINE"),
            ("curl", "TUMAS_CURL"),
            ("flatpak", "TUMAS_FLATPAK"),
            ("sha256sum", "TUMAS_SHA256SUM"),
            ("sha512sum", "TUMAS_SHA512SUM"),
        ] {
            comando.env(variabile, self.0.join(programma));
        }
        comando
    }

    fn registro(&self) -> String {
        match fs::read_to_string(self.0.join("registro")) {
            Ok(registro) => registro,
            Err(errore) if errore.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(errore) => panic!("{errore}"),
        }
    }

    fn verifica_pulizia(&self) {
        assert!(fs::read_dir(self.0.join("tmp")).unwrap().next().is_none());
    }

    fn verifica_nessuna_installazione(&self) {
        let registro = self.registro();
        assert_eq!(
            registro
                .lines()
                .filter(|riga| riga.starts_with("wine\t"))
                .collect::<Vec<_>>(),
            ["wine\t--version"]
        );
        self.verifica_pulizia();
    }

    fn verifica_chiamate_wine(
        &self,
        file: &[&str],
        impostazioni: impl IntoIterator<Item = String>,
    ) {
        let registro = self.registro();
        let chiamate: Vec<_> = registro
            .lines()
            .filter(|riga| riga.starts_with("wine\t"))
            .collect();
        let (_, argomenti) = chiamate[1].split_once('\t').unwrap();
        let (primo_file, _) = argomenti.split_once('\t').unwrap();
        let cartella = std::path::Path::new(primo_file).parent().unwrap();
        assert_eq!(cartella.parent().unwrap(), self.0.join("tmp"));
        let mut attese = vec!["wine\t--version".into()];
        attese.extend(
            file.iter()
                .map(|nome| installazione(cartella.join(nome).to_str().unwrap())),
        );
        attese.extend(impostazioni);
        assert_eq!(chiamate, attese);
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn verifica_errore(output: &Output, testo: &str) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(testo), "{stderr:?}");
    assert!(!stderr.contains("dato-ricevuto"), "{stderr:?}");
}

#[test]
fn elenca_senza_eseguire_programmi() {
    let prova = Prova::nuova("elenco");
    for (lingua, elenco) in [("it", ELENCO_IT), ("en", ELENCO_EN)] {
        let output = prova
            .comando(&[])
            .env("TUMAS_LINGUA", lingua)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stdout, elenco.as_bytes());
        assert!(output.stderr.is_empty(), "{output:?}");
    }
    assert!(prova.registro().is_empty());
    prova.verifica_pulizia();
}

#[test]
fn elenca_in_json_nella_lingua_del_sistema_senza_eseguire_programmi() {
    let prova = Prova::nuova("elenco-json");
    let cartella = prova.0.join("tmp");
    let prefisso = cartella.join("prefisso Wine");
    let prefisso = prefisso.to_str().unwrap();
    for (locale, scopo_vcredist, scopo_dotnet, nota) in [
        (
            "it_IT.UTF-8",
            "programmi scritti con Visual C++ 2017 e successivi",
            "programmi Windows che usano .NET 10",
            "Secondo la licenza, il software può raccogliere dati d'uso e inviarli a Microsoft.",
        ),
        (
            "en_US.UTF-8",
            "programs written with Visual C++ 2017 and later",
            "Windows programs that use .NET 10",
            "Under the license, the software may collect usage data and send it to Microsoft.",
        ),
    ] {
        for (wineprefix, destinazione) in [
            (Some(prefisso), prefisso),
            (Some(""), "~/.wine"),
            (None, "~/.wine"),
        ] {
            let mut comando = prova.comando(&["--json"]);
            comando
                .current_dir(&cartella)
                .env("HOME", &cartella)
                .env_remove("TUMAS_LINGUA")
                .env("LC_ALL", locale);
            if let Some(valore) = wineprefix {
                comando.env("WINEPREFIX", valore);
            }
            let output = comando.output().unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(output.stderr.is_empty(), "{output:?}");
            let elenco: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                elenco,
                json!({
                    "destinazione": destinazione,
                    "componenti": [
                        {
                            "nome": "vcredist",
                            "titolo": "Microsoft Visual C++ v14 Redistributable (x64, x86)",
                            "scopo": scopo_vcredist,
                            "dimensione_mb": 26,
                            "licenza": "https://aka.ms/VCRedistLicense",
                            "nota": null
                        },
                        {
                            "nome": "dotnet",
                            "titolo": "Microsoft .NET Desktop Runtime 10 (x64, x86)",
                            "scopo": scopo_dotnet,
                            "dimensione_mb": 116,
                            "licenza": "https://dotnet.microsoft.com/en-us/dotnet_library_license.htm",
                            "nota": nota
                        }
                    ]
                })
            );
        }
    }
    assert!(!prova.0.join("registro").exists());
    prova.verifica_pulizia();
}

#[test]
fn rifiuta_argomenti_con_json_prima_di_eseguire_programmi() {
    let prova = Prova::nuova("argomenti-json");
    let cartella = prova.0.join("tmp");
    for (lingua, conflitto, sconosciuto) in [
        (
            "it",
            "--json mostra solo l'elenco: non si usa con componenti o --accept-license.\n",
            "Componente sconosciuto «altro». Componenti validi: vcredist, dotnet.\n",
        ),
        (
            "en",
            "--json only shows the list: it cannot be used with components or --accept-license.\n",
            "Unknown component \"altro\". Valid components: vcredist, dotnet.\n",
        ),
    ] {
        for (argomenti, errore) in [
            (&["--json", "vcredist"][..], conflitto),
            (&["--json", "--accept-license"][..], conflitto),
            (&["vcredist", "--accept-license", "--json"][..], conflitto),
            (&["--json", "altro"][..], sconosciuto),
        ] {
            let output = prova
                .comando(argomenti)
                .current_dir(&cartella)
                .env("HOME", &cartella)
                .env("TUMAS_LINGUA", lingua)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(1), "{output:?}");
            assert!(output.stdout.is_empty(), "{output:?}");
            assert_eq!(String::from_utf8_lossy(&output.stderr), errore);
        }
    }
    assert!(!prova.0.join("registro").exists());
    prova.verifica_pulizia();
}

#[test]
fn valida_i_nomi_prima_di_eseguire_programmi() {
    let prova = Prova::nuova("nomi");
    let output = prova.comando(&["vcredist", "altro"]).output().unwrap();
    verifica_errore(
        &output,
        "Componente sconosciuto «altro». Componenti validi: vcredist, dotnet.",
    );
    let output = prova.comando(&["--accept-license"]).output().unwrap();
    verifica_errore(&output, "--accept-license richiede almeno un componente.");
    assert!(prova.registro().is_empty());
}

#[test]
fn rifiuta_wine_assente_o_non_funzionante() {
    let prova = Prova::nuova("senza-wine");
    let output = prova
        .comando(&["vcredist", "--accept-license"])
        .env("TUMAS_WINE", prova.0.join("inesistente"))
        .output()
        .unwrap();
    verifica_errore(&output, "Impossibile eseguire wine --version");
    assert!(prova.registro().is_empty());
    let output = prova
        .comando(&["vcredist", "--accept-license"])
        .env("VERSIONE_USCITA", "1")
        .output()
        .unwrap();
    verifica_errore(&output, "wine è uscito con codice 1.");
    assert_eq!(prova.registro(), "wine\t--version\n");
    prova.verifica_pulizia();
}

#[test]
fn senza_terminale_chiede_l_opzione_senza_scaricare() {
    let prova = Prova::nuova("senza-terminale");
    let output = prova.comando(&["dotnet", "vcredist"]).output().unwrap();
    verifica_errore(
        &output,
        "Per accettare le licenze senza un terminale, usa --accept-license.",
    );
    assert_eq!(output.stdout, CONSENSO_IT.as_bytes());
    assert!(!prova.registro().contains("curl\t"));
    prova.verifica_nessuna_installazione();
}

fn scaricamento(secondi: u32, limite: u32, file: &str, indirizzo: &str) -> String {
    format!(
        "{CURL}\t--max-time\t{secondi}\t--max-filesize\t{limite}\t--output\t{file}\t--\t{indirizzo}"
    )
}

fn installazione(file: &str) -> String {
    format!("wine\t{file}\t/install\t/quiet\t/norestart")
}

fn reg_add(chiave: &str, nome: &str, valore: &str) -> String {
    format!("wine\treg\tadd\t{chiave}\t/v\t{nome}\t/t\tREG_SZ\t/d\t{valore}\t/f")
}

fn reg_vcredist() -> [String; 12] {
    [
        "concrt140",
        "msvcp140",
        "msvcp140_1",
        "msvcp140_2",
        "msvcp140_atomic_wait",
        "msvcp140_codecvt_ids",
        "vcamp140",
        "vccorlib140",
        "vcomp140",
        "vcruntime140",
        "vcruntime140_1",
        "vcruntime140_threads",
    ]
    .map(|dll| reg_add(r"HKCU\Software\Wine\DllOverrides", dll, "native,builtin"))
}

fn reg_dotnet() -> [String; 3] {
    let caratteri = r"HKCU\Software\Wine\Fonts\Replacements";
    [
        reg_add(
            r"HKCU\Environment",
            "DOTNET_SYSTEM_GLOBALIZATION_USENLS",
            "1",
        ),
        format!("wine\treg\tquery\t{caratteri}\t/v\tArial"),
        reg_add(caratteri, "Arial", "Liberation Sans"),
    ]
}

#[test]
fn controlla_tutti_i_file_e_installa_in_ordine_senza_doppioni() {
    let prova = Prova::nuova("ordine");
    let output = prova
        .comando(&[
            "dotnet",
            "vcredist",
            "dotnet",
            "--accept-license",
            "vcredist",
        ])
        .env("WINEPREFIX", "")
        .env("WINE_FIGLIO", FILE[0])
        .output()
        .unwrap();
    fs::write(prova.0.join("ferma-figlio"), "").unwrap();
    let fine = prova.0.join("figlio-finito");
    let attesa = std::time::Instant::now();
    while !fine.exists() && attesa.elapsed().as_secs() < 1 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(fine.exists(), "attesa dello stderr del figlio");
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let mut atteso = CONSENSO_IT.to_owned();
    for file in FILE {
        atteso.push_str(&format!("Scaricamento di {file}…\n"));
    }
    for (componente, file) in [("vcredist", &FILE[..2]), ("dotnet", &FILE[2..])] {
        for nome in file {
            atteso.push_str(&format!("Installazione di {nome}…\n"));
        }
        atteso.push_str(&format!("Configurazione di Wine per {componente}…\n"));
    }
    atteso.push_str(FINE_IT);
    assert_eq!(stdout, atteso);

    let registro = prova.registro();
    let chiamate: Vec<_> = registro.lines().collect();
    let (_, argomenti) = chiamate[4].split_once("\t--output\t").unwrap();
    let (file_vc, _) = argomenti.split_once('\t').unwrap();
    let cartella = std::path::Path::new(file_vc).parent().unwrap();
    assert_eq!(cartella.parent().unwrap(), prova.0.join("tmp"));
    let file = FILE.map(|nome| cartella.join(nome).to_str().unwrap().to_owned());
    let mut attese = vec![
        "wine\t--version".into(),
        BOTTLES.into(),
        BOTTLES.replace("--user", "--system"),
    ];
    for (arch, file) in ["x64", "x86"].into_iter().zip(&file[..2]) {
        attese.push(format!(
            "{CURL}\t--head\t--location\t--proto-redir\t=https\t--max-redirs\t5\t--max-time\t60\t--output\t/dev/null\t--write-out\t%{{url_effective}}\t--\thttps://aka.ms/vc14/vc_redist.{arch}.exe"
        ));
        attese.push(scaricamento(1800, 67108864, file, &indirizzo_vc(arch)));
        attese.push(format!("sha256sum\t--\t{file}"));
    }
    attese.push(scaricamento(
        60,
        10485760,
        cartella.join("releases.json").to_str().unwrap(),
        RELEASE,
    ));
    for (arch, file) in ["x64", "x86"].into_iter().zip(&file[2..]) {
        attese.push(scaricamento(1800, 134217728, file, &indirizzo_dotnet(arch)));
        attese.push(format!("sha512sum\t--\t{file}"));
    }
    attese.extend(file[..2].iter().map(|file| installazione(file)));
    attese.extend(reg_vcredist());
    attese.extend(file[2..].iter().map(|file| installazione(file)));
    attese.extend(reg_dotnet());
    assert_eq!(chiamate, attese);
    assert_eq!(
        fs::read_to_string(prova.0.join("ambiente")).unwrap(),
        "definita:-all\n".repeat(19)
    );
    prova.verifica_pulizia();
}

#[test]
fn conserva_winedebug_definita_e_mostra_l_uscita_in_inglese() {
    let atteso = format!(
        "{CONSENSO_VC_EN}Downloading vcredist-x64.exe…
Downloading vcredist-x86.exe…
Installing vcredist-x64.exe…
Installing vcredist-x86.exe…
Configuring Wine for vcredist…
{FINE_EN}"
    );
    for (caso, valore) in [("winedebug-definita", "fixme-all"), ("winedebug-vuota", "")] {
        let prova = Prova::nuova(caso);
        let output = prova
            .comando(&["vcredist", "--accept-license"])
            .env("WINEDEBUG", valore)
            .env("WINE_STDERR", "1")
            .env("TUMAS_LINGUA", "en")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("MESA-EGL: warning: DRI3 error (vcredist-x64.exe)"));
        assert!(stderr.contains("wine: created the configuration directory"));
        assert_eq!(String::from_utf8(output.stdout).unwrap(), atteso);
        assert_eq!(
            fs::read_to_string(prova.0.join("ambiente")).unwrap(),
            format!("definita:{valore}\n").repeat(14)
        );
        prova.verifica_chiamate_wine(&FILE[..2], reg_vcredist());
        prova.verifica_pulizia();
    }
}

#[test]
fn mostra_l_uscita_completa_dei_due_componenti_in_inglese() {
    let prova = Prova::nuova("uscita-inglese");
    let output = prova
        .comando(&["vcredist", "dotnet", "--accept-license"])
        .env("TUMAS_LINGUA", "en")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "{CONSENSO_VC_EN}{CONSENSO_DOTNET_EN}Downloading vcredist-x64.exe…
Downloading vcredist-x86.exe…
Downloading dotnet-x64.exe…
Downloading dotnet-x86.exe…
Installing vcredist-x64.exe…
Installing vcredist-x86.exe…
Configuring Wine for vcredist…
Installing dotnet-x64.exe…
Installing dotnet-x86.exe…
Configuring Wine for dotnet…
{FINE_EN}"
        )
    );
    prova.verifica_pulizia();
}

#[test]
fn rifiuta_indirizzi_vc_e_impronte_non_valide() {
    let indirizzo = indirizzo_vc("x86");
    for (nome, url, errore) in [
        (
            "senza-sha",
            format!("{HOST_VC}dato-ricevuto/vc_redist.x86.exe"),
            "Impronta SHA-256",
        ),
        (
            "host",
            indirizzo.replace(HOST_VC, "https://dato-ricevuto.example/"),
            "Indirizzo finale",
        ),
        (
            "host-simile",
            indirizzo.replace(".com/", ".com.esempio.it/"),
            "Indirizzo finale",
        ),
        (
            "http",
            indirizzo.replace("https:", "http:"),
            "Indirizzo finale",
        ),
        (
            "query",
            format!("{indirizzo}?dato-ricevuto"),
            "Indirizzo finale",
        ),
    ] {
        let prova = Prova::nuova(nome);
        let output = prova
            .comando(&["vcredist", "--accept-license"])
            .env("VC_X86", url)
            .output()
            .unwrap();
        verifica_errore(&output, errore);
        assert!(!prova.registro().contains("/vcredist-x86.exe\t--\t"));
        prova.verifica_nessuna_installazione();
    }
}

#[test]
fn rifiuta_metadati_dotnet_non_validi() {
    for (caso, errore) in [
        ("json", "JSON delle versioni di .NET non valido."),
        (
            "voce",
            "File windowsdesktop-runtime-win-x86.exe non trovato",
        ),
        ("hash", "Impronta SHA-512 di .NET assente o non valida."),
        ("url", "Indirizzo di .NET non valido."),
    ] {
        let prova = Prova::nuova(caso);
        let mut release = release_valida();
        let file = &mut release["releases"][1]["windowsdesktop"]["files"][1];
        match caso {
            "voce" => file["name"] = json!("dato-ricevuto"),
            "hash" => file["hash"] = json!("dato-ricevuto"),
            "url" => {
                file["url"] = json!("https://builds.dotnet.microsoft.com.esempio.it/dato-ricevuto")
            }
            _ => {}
        }
        if caso == "json" {
            prova.release("{dato-ricevuto");
        } else {
            prova.release(&release.to_string());
        }
        let output = prova
            .comando(&["vcredist", "dotnet", "--accept-license"])
            .output()
            .unwrap();
        verifica_errore(&output, errore);
        prova.verifica_nessuna_installazione();
    }
}

#[test]
fn rifiuta_file_incompleti_troppo_grandi_o_con_impronta_errata() {
    for (caso, variabile, file, errore) in [
        (
            "sha256",
            "IMPRONTA_SBAGLIATA",
            FILE[1],
            "Impronta non corrispondente",
        ),
        (
            "sha512",
            "IMPRONTA_SBAGLIATA",
            FILE[3],
            "Impronta non corrispondente",
        ),
        (
            "assente",
            "IMPRONTA_ASSENTE",
            FILE[3],
            "Impronta non corrispondente",
        ),
        (
            "illeggibile",
            "IMPRONTA_FALLISCE",
            FILE[3],
            "sha512sum è uscito con codice 1",
        ),
        (
            "grande-vc",
            "GRANDE",
            FILE[1],
            "supera il limite di 67108864 byte",
        ),
        (
            "grande-dotnet",
            "GRANDE",
            FILE[3],
            "supera il limite di 134217728 byte",
        ),
        (
            "grande-json",
            "GRANDE",
            "releases.json",
            "supera il limite di 10485760 byte",
        ),
        ("curl", "CURL_FALLISCE", FILE[3], "curl: errore simulato"),
        ("curl-vc", "CURL_FALLISCE", FILE[1], "curl: errore simulato"),
    ] {
        let prova = Prova::nuova(caso);
        let output = prova
            .comando(&["vcredist", "dotnet", "--accept-license"])
            .env(variabile, file)
            .output()
            .unwrap();
        verifica_errore(&output, errore);
        if variabile == "CURL_FALLISCE" {
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(stdout.ends_with(&format!("Scaricamento di {file}…\n")));
            assert!(!stdout.contains("Installazione di "));
        }
        prova.verifica_nessuna_installazione();
    }
}

#[test]
fn accetta_102_e_194_e_avvisa_di_bottles() {
    let avviso = "Bottles is installed. tumas compat run opens programs with Bottles, \
                  which uses its own libraries. These components apply only to system Wine.\n";
    for (codice, bottles) in ["0", "102", "194"]
        .into_iter()
        .flat_map(|codice| [(codice, "0"), (codice, "1")])
    {
        let prova = Prova::nuova(&format!("{codice}-{bottles}"));
        let output = prova
            .comando(&["dotnet", "--accept-license"])
            .env("WINE_USCITA", codice)
            .env("BOTTLES_INSTALLATO", bottles)
            .env("WINE_STDERR", "1")
            .env("WINEPREFIX", "/home/utente/prefisso di prova")
            .env("TUMAS_LINGUA", "en")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stdout.contains("  Installs in: /home/utente/prefisso di prova\n"));
        assert!(stdout.contains("  Downloads: dotnet-x64.exe, dotnet-x86.exe\n"));
        assert!(stdout.ends_with(FINE_EN));
        assert_eq!(
            stdout
                .matches("a newer version was already installed")
                .count(),
            if codice == "102" { 2 } else { 0 }
        );
        assert!(!stdout.contains("[y/N]"));
        assert_eq!(stderr, if bottles == "1" { avviso } else { "" });
        prova.verifica_chiamate_wine(&FILE[2..], reg_dotnet());
        prova.verifica_pulizia();
    }
}

#[test]
fn si_ferma_al_primo_errore_e_indica_i_file_installati() {
    for (caso, codice, indice, completati) in [
        ("wine-errore", "0", 2, "vcredist-x64.exe, vcredist-x86.exe"),
        ("wine-primo-file", "0", 0, "nessuno"),
        ("wine-secondo-file", "0", 1, "vcredist-x64.exe"),
        ("wine-secondo-file-102", "102", 1, "vcredist-x64.exe"),
        ("wine-secondo-file-194", "194", 1, "vcredist-x64.exe"),
    ] {
        let prova = Prova::nuova(caso);
        let file = FILE[indice];
        let output = prova
            .comando(&["vcredist", "dotnet", "--accept-license"])
            .env("WINE_FALLISCE", file)
            .env("WINE_STDERR", "1")
            .env("WINE_USCITA", codice)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let tecnico = format!("MESA-EGL: warning: DRI3 error ({file})\n");
        let errore = format!(
            "Installazione di {file} non riuscita: wine è uscito con codice 42.\nFile già installati in questa esecuzione: {completati}.\n"
        );
        assert_eq!(
            output.stderr,
            [tecnico.as_bytes(), b"\xff\n", errore.as_bytes()].concat()
        );
        if indice < 2 {
            prova.verifica_chiamate_wine(&FILE[..=indice], []);
        } else {
            let registro = prova.registro();
            let installazioni: Vec<_> = registro
                .lines()
                .filter(|riga| riga.starts_with("wine\t") && riga.ends_with("/norestart"))
                .collect();
            assert_eq!(installazioni.len(), indice + 1);
            for (riga, file) in installazioni.iter().zip(FILE) {
                assert!(riga.contains(&format!("/{file}\t")));
            }
            assert_eq!(
                registro
                    .lines()
                    .filter(|riga| riga.starts_with("wine\treg\t"))
                    .collect::<Vec<_>>(),
                reg_vcredist()
            );
        }
        prova.verifica_pulizia();
    }
}

#[test]
fn conserva_la_sostituzione_di_arial_gia_presente() {
    let prova = Prova::nuova("arial-presente");
    let output = prova
        .comando(&["dotnet", "--accept-license"])
        .env("REG_QUERY_USCITA", "0")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.ends_with(FINE_IT));
    assert!(!stdout.contains("stdout di reg"));
    prova.verifica_chiamate_wine(&FILE[2..], reg_dotnet().into_iter().take(2));
    prova.verifica_pulizia();
}

#[test]
fn segnala_l_errore_della_query_di_arial() {
    let prova = Prova::nuova("query-errore");
    let output = prova
        .comando(&["dotnet", "--accept-license"])
        .env("REG_QUERY_USCITA", "2")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Configurazione di Wine per dotnet non riuscita: wine è uscito con codice 2.
File già installati in questa esecuzione: dotnet-x64.exe, dotnet-x86.exe.\n"
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.ends_with("Configurazione di Wine per dotnet…\n"));
    assert!(!stdout.contains(FINE_IT));
    assert!(!stdout.contains("stdout di reg"));
    prova.verifica_chiamate_wine(&FILE[2..], reg_dotnet().into_iter().take(2));
    prova.verifica_pulizia();
}

#[test]
fn segnala_l_errore_di_scrittura_nel_registro_nelle_due_lingue() {
    for (lingua, valore, progresso, fine, atteso) in [
        (
            "it",
            "DOTNET_SYSTEM_GLOBALIZATION_USENLS",
            "Configurazione di Wine per dotnet…\n",
            FINE_IT,
            "Configurazione di Wine per dotnet non riuscita: wine è uscito con codice 43.
File già installati in questa esecuzione: vcredist-x64.exe, vcredist-x86.exe, dotnet-x64.exe, dotnet-x86.exe.\n",
        ),
        (
            "en",
            "concrt140",
            "Configuring Wine for vcredist…\n",
            FINE_EN,
            "Wine configuration for vcredist failed: wine exited with code 43.
Files already installed in this run: vcredist-x64.exe, vcredist-x86.exe.\n",
        ),
    ] {
        let prova = Prova::nuova(lingua);
        let output = prova
            .comando(&["vcredist", "dotnet", "--accept-license"])
            .env("TUMAS_LINGUA", lingua)
            .env("REG_ADD_FALLISCE", valore)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            format!("stderr di reg add\n{atteso}")
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.ends_with(progresso));
        assert!(!stdout.contains(fine));
        assert!(!stdout.contains("stdout di reg"));
        if lingua == "en" {
            prova.verifica_chiamate_wine(&FILE[..2], reg_vcredist().into_iter().take(1));
        } else {
            assert!(prova.registro().ends_with(&format!("{}\n", reg_dotnet()[0])));
        }
        prova.verifica_pulizia();
    }
}
