#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
    process::{self, Command, Output},
};

use serde_json::{Value, json};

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
const ARGOMENTI_LSBLK: &str = "---\n-J\n-b\n-o\nNAME,PATH,SIZE,FSTYPE,PARTTYPE,LABEL,MOUNTPOINTS\n";

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-migra-{}-{nome}", process::id()));
        if cartella.exists() {
            fs::remove_dir_all(&cartella).unwrap();
        }
        fs::create_dir(&cartella).unwrap();
        let prova = Self(cartella);
        let script = prova.0.join("lsblk");
        fs::write(&script, LSBLK).unwrap();
        fs::set_permissions(script, fs::Permissions::from_mode(0o700)).unwrap();
        prova
    }

    fn comando(&self) -> Command {
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .args(["migra", "trova"])
            .env("TUMAS_LSBLK", self.0.join("lsblk"))
            .env("TUMAS_ARGOMENTI_LSBLK", self.0.join("argomenti-lsblk"))
            .env("TUMAS_LSBLK_FILE", self.0.join("dischi.json"))
            .env_remove("TUMAS_LSBLK_USCITA");
        comando
    }

    fn scrivi_dischi(&self, blocchi: Value) {
        fs::write(
            self.0.join("dischi.json"),
            json!({"blockdevices": blocchi}).to_string(),
        )
        .unwrap();
    }

    fn verifica_chiamate(&self, numero: usize) {
        let registro = self.0.join("argomenti-lsblk");
        if numero == 0 {
            assert!(!registro.exists());
        } else {
            assert_eq!(
                fs::read_to_string(registro).unwrap(),
                ARGOMENTI_LSBLK.repeat(numero)
            );
        }
    }

    fn ntfs_montata(&self) -> PathBuf {
        let montaggio = self.0.join("Windows");
        self.scrivi_dischi(json!([{
            "name": "sda",
            "children": [{
                "fstype": "ntfs",
                "mountpoints": [null, "", montaggio, self.0.join("ignorata")]
            }]
        }]));
        montaggio
    }

    fn testo(&self) -> String {
        let output = esegui(&mut self.comando());
        assert!(output.stderr.is_empty(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn json(&self) -> Value {
        let output = esegui(self.comando().arg("--json"));
        assert!(output.stderr.is_empty(), "{output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn esegui(comando: &mut Command) -> Output {
    let output = comando.output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    output
}

fn riepilogo_vuoto() -> Value {
    json!({"profili": [], "ntfs_non_montate": [], "bitlocker": [], "errori": []})
}

#[test]
fn elenca_profili_e_conta_file_e_byte() {
    let prova = Prova::nuova("profili");
    let montaggio = prova.ntfs_montata();
    let users = montaggio.join("Users");
    let mario = users.join("Mario");
    let cartelle = [
        ("Desktop", "Scrivania", 3, 1536, "1,5 KiB"),
        ("Documents", "Documenti", 1, 7, "7 B"),
        ("Pictures", "Immagini", 0, 0, "0 B"),
        ("Music", "Musica", 0, 0, "0 B"),
        ("Videos", "Video", 0, 0, "0 B"),
        ("Downloads", "Scaricati", 0, 0, "0 B"),
    ];
    for (nome, ..) in cartelle {
        fs::create_dir_all(mario.join(nome)).unwrap();
    }
    fs::create_dir(mario.join("Desktop/Sotto")).unwrap();
    fs::write(mario.join("Desktop/vuoto"), []).unwrap();
    fs::write(mario.join("Desktop/primo"), [0; 512]).unwrap();
    fs::write(mario.join("Desktop/Sotto/secondo"), [0; 1024]).unwrap();
    fs::write(mario.join("Documents/file"), [0; 7]).unwrap();

    for escluso in [
        "dEfAuLt",
        "Default User",
        "ALL USERS",
        "Public",
        "defaultuser0",
    ] {
        fs::create_dir(users.join(escluso)).unwrap();
    }
    fs::write(users.join("Paolo"), []).unwrap();
    symlink(&mario, users.join("Collegato")).unwrap();

    let mut testo = format!(
        "Partizione NTFS: {}\nProfilo: Mario ({})\n",
        montaggio.display(),
        mario.display()
    );
    let mut cartelle_json = Vec::new();
    for (nome, etichetta, file, byte, dimensione) in cartelle {
        let percorso = mario.join(nome);
        testo.push_str(&format!(
            "  {etichetta}: {} ({file} file, {dimensione})\n",
            percorso.display()
        ));
        cartelle_json.push(json!({"nome": nome, "percorso": percorso, "file": file, "byte": byte}));
    }
    assert_eq!(prova.testo(), testo);
    let mut atteso = riepilogo_vuoto();
    atteso["profili"] = json!([{"nome": "Mario", "radice": mario, "cartelle": cartelle_json}]);
    assert_eq!(prova.json(), atteso);
    prova.verifica_chiamate(2);
}

#[test]
fn salta_i_collegamenti_simbolici() {
    let prova = Prova::nuova("collegamenti");
    let montaggio = prova.ntfs_montata();
    let mario = montaggio.join("Users/Mario");
    let desktop = mario.join("Desktop");
    let esterna = prova.0.join("esterna");
    fs::create_dir_all(&desktop).unwrap();
    fs::create_dir_all(esterna.join("Desktop")).unwrap();
    fs::write(esterna.join("grande"), [0; 4096]).unwrap();
    fs::write(desktop.join("reale"), [0; 11]).unwrap();
    symlink(esterna.join("grande"), desktop.join("file")).unwrap();
    symlink(&esterna, desktop.join("cartella")).unwrap();
    symlink(&esterna, mario.join("Pictures")).unwrap();
    symlink(&esterna, mario.join("OneDrive")).unwrap();
    symlink(montaggio.join("Users"), prova.0.join("Users")).unwrap();
    prova.scrivi_dischi(json!([
        {"fstype": "ntfs", "mountpoints": [montaggio]},
        {"fstype": "ntfs", "mountpoints": [prova.0]}
    ]));

    let mut atteso = riepilogo_vuoto();
    atteso["profili"] = json!([{
        "nome": "Mario", "radice": mario,
        "cartelle": [{"nome": "Desktop", "percorso": desktop, "file": 1, "byte": 11}]
    }]);
    assert_eq!(prova.json(), atteso);
}

#[test]
fn elenca_le_cartelle_note_di_onedrive_e_ordina_i_profili() {
    let prova = Prova::nuova("onedrive");
    let montaggio = prova.ntfs_montata();
    let users = montaggio.join("Users");
    let mario = users.join("Mario");
    fs::create_dir_all(mario.join("OneDrive/Altro")).unwrap();
    for nome in ["mario", "alba", "Alba"] {
        fs::create_dir(users.join(nome)).unwrap();
    }
    let mut testo = format!("Partizione NTFS: {}\n", montaggio.display());
    let mut profili = Vec::new();
    for nome in ["Alba", "alba", "Mario", "mario"] {
        let radice = users.join(nome);
        testo.push_str(&format!("Profilo: {nome} ({})\n", radice.display()));
        let mut cartelle = Vec::new();
        if nome == "Mario" {
            for (cartella, etichetta) in [
                ("OneDrive/Desktop", "OneDrive/Scrivania"),
                ("OneDrive/Documents", "OneDrive/Documenti"),
                ("OneDrive/Pictures", "OneDrive/Immagini"),
            ] {
                let percorso = mario.join(cartella);
                fs::create_dir(&percorso).unwrap();
                fs::write(percorso.join("file"), [0; 13]).unwrap();
                testo.push_str(&format!(
                    "  {etichetta}: {} (1 file, 13 B)\n",
                    percorso.display()
                ));
                cartelle
                    .push(json!({"nome": cartella, "percorso": percorso, "file": 1, "byte": 13}));
            }
        }
        profili.push(json!({"nome": nome, "radice": radice, "cartelle": cartelle}));
    }
    assert_eq!(prova.testo(), testo);
    let mut atteso = riepilogo_vuoto();
    atteso["profili"] = json!(profili);
    assert_eq!(prova.json(), atteso);
}

#[test]
fn segnala_che_non_ci_sono_partizioni_ntfs() {
    let prova = Prova::nuova("ext4");
    prova.scrivi_dischi(json!([{"fstype": "ext4"}]));
    assert_eq!(prova.testo(), "Nessuna partizione NTFS montata.\n");
    assert_eq!(prova.json(), riepilogo_vuoto());
}

#[test]
fn consiglia_come_aprire_ntfs_non_montata_e_bitlocker() {
    let prova = Prova::nuova("consigli");
    prova.scrivi_dischi(json!([
        {"fstype": "ntfs", "path": "/dev/nvme0n1p3", "name": "nvme0n1p3", "label": " Windows ",
         "mountpoints": [null, ""]},
        {"fstype": "bitlocker", "path": "/dev/nvme0n1p4", "mountpoints": ["/cifrata"]}
    ]));
    assert_eq!(
        prova.testo(),
        concat!(
            "Nessuna partizione NTFS montata.\n",
            "Partizione NTFS non montata: /dev/nvme0n1p3\n",
            "  Aprila in Dolphin oppure montala in sola lettura con: udisksctl mount -b /dev/nvme0n1p3 -o ro\n",
            "Partizione BitLocker: /dev/nvme0n1p4\n",
            "  Sbloccala in Dolphin con la password o la chiave di ripristino.\n"
        )
    );
    assert_eq!(
        prova.json(),
        json!({
            "profili": [],
            "ntfs_non_montate": [{"percorso": "/dev/nvme0n1p3", "etichetta": "Windows"}],
            "bitlocker": [{"percorso": "/dev/nvme0n1p4"}],
            "errori": []
        })
    );
}

#[test]
fn gestisce_il_fallimento_di_lsblk() {
    let prova = Prova::nuova("fallimento");
    let errore = "Avviso: impossibile leggere i dischi: lsblk è uscito con codice 1.\n";
    let output = esegui(prova.comando().env("TUMAS_LSBLK_USCITA", "1"));
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, errore.as_bytes());

    let output = esegui(prova.comando().env("TUMAS_LSBLK_USCITA", "1").arg("--json"));
    assert_eq!(output.stderr, errore.as_bytes());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        riepilogo_vuoto()
    );
    prova.verifica_chiamate(2);
}

#[test]
fn gestisce_lsblk_assente() {
    let prova = Prova::nuova("assente");
    let output = esegui(prova.comando().env("TUMAS_LSBLK", prova.0.join("assente")));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .starts_with("Avviso: impossibile leggere i dischi: lsblk non è disponibile: ")
    );
    prova.verifica_chiamate(0);
}

#[test]
fn gestisce_il_json_di_lsblk_non_valido() {
    let prova = Prova::nuova("non-valido");
    fs::write(prova.0.join("dischi.json"), "non json").unwrap();
    let output = esegui(&mut prova.comando());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .starts_with("Avviso: impossibile leggere i dischi: Output di lsblk non valido: ")
    );
    prova.verifica_chiamate(1);
}

#[test]
fn riconosce_i_tipi_in_maiuscolo_e_visita_i_figli_in_ordine() {
    let prova = Prova::nuova("maiuscole");
    prova.scrivi_dischi(json!([
        {"fstype": "NTFS", "name": "sda", "children": [
            {"fstype": "NTFS", "name": "sda1", "label": "  "},
            {"fstype": "BITLOCKER", "children": [{"fstype": "NTFS", "name": "dm-0"}]}
        ]},
        {"fstype": "BITLOCKER", "path": "/dev/sdb"}
    ]));
    assert_eq!(
        prova.json(),
        json!({
            "profili": [],
            "ntfs_non_montate": [
                {"percorso": "sda", "etichetta": null},
                {"percorso": "sda1", "etichetta": null},
                {"percorso": "dm-0", "etichetta": null}
            ],
            "bitlocker": [{"percorso": "sconosciuto"}, {"percorso": "/dev/sdb"}],
            "errori": []
        })
    );
}

#[test]
fn conta_gli_errori_di_lettura_e_continua_con_le_altre_partizioni() {
    let prova = Prova::nuova("errori");
    let file = prova.0.join("file");
    let montaggio = prova.0.join("Windows");
    fs::write(&file, []).unwrap();
    fs::create_dir(&montaggio).unwrap();
    prova.scrivi_dischi(json!([
        {"fstype": "ntfs", "mountpoints": [file]},
        {"fstype": "ntfs", "mountpoints": [montaggio]}
    ]));
    let percorso = file.join("Users");
    let messaggio = fs::symlink_metadata(&percorso).unwrap_err().to_string();

    let output = esegui(&mut prova.comando());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "Partizione NTFS: {}\nPartizione NTFS: {}\nNessun profilo utente di Windows trovato.\nErrori di lettura: 1\n",
            file.display(),
            montaggio.display()
        )
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!(
            "Avviso: impossibile leggere «{}»: {messaggio}\n",
            percorso.display()
        )
    );
    let mut atteso = riepilogo_vuoto();
    atteso["errori"] = json!([{"percorso": percorso, "messaggio": messaggio}]);
    assert_eq!(prova.json(), atteso);
}
