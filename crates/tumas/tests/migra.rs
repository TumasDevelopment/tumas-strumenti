#![cfg(unix)]

mod comune;

use std::{
    env, fs,
    fs::{File, FileTimes},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{self, Command, Output},
    time::{Duration, SystemTime},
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
const TIPO_RIPRISTINO: &str = concat!("DE94BBA4-06D1-4D40", "-A16A-BFD50179D6AC");
const NOMI_ONEDRIVE: [(&str, &str); 6] = [
    ("OneDrive/Desktop", "OneDrive/Scrivania"),
    ("OneDrive/Scrivania", "OneDrive/Scrivania"),
    ("OneDrive/Documents", "OneDrive/Documenti"),
    ("OneDrive/Documenti", "OneDrive/Documenti"),
    ("OneDrive/Pictures", "OneDrive/Immagini"),
    ("OneDrive/Immagini", "OneDrive/Immagini"),
];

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
        comune::crea_programma(&script, LSBLK);
        prova
    }

    fn comando(&self) -> Command {
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .args(["migrate", "find"])
            .env("TUMAS_LINGUA", "it")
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

    fn testo_in_inglese(&self) -> String {
        let output = esegui(self.comando().env("TUMAS_LINGUA", "en"));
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
    assert_eq!(
        prova.testo_in_inglese(),
        format!(
            concat!(
                "NTFS partition: {}\n",
                "Profile: Mario ({mario})\n",
                "  Desktop: {mario}/Desktop (3 files, 1,5 KiB)\n",
                "  Documents: {mario}/Documents (1 file, 7 B)\n",
                "  Pictures: {mario}/Pictures (0 files, 0 B)\n",
                "  Music: {mario}/Music (0 files, 0 B)\n",
                "  Videos: {mario}/Videos (0 files, 0 B)\n",
                "  Downloads: {mario}/Downloads (0 files, 0 B)\n"
            ),
            montaggio.display(),
            mario = mario.display()
        )
    );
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
fn trova_elenca_tutti_i_nomi_di_onedrive_in_ordine() {
    let prova = Prova::nuova("onedrive-tutti-i-nomi");
    let montaggio = prova.ntfs_montata();
    let radice = montaggio.join("Users/Mario");
    let mut testo = format!(
        "Partizione NTFS: {}\nProfilo: Mario ({})\n",
        montaggio.display(),
        radice.display()
    );
    let mut cartelle = Vec::new();
    for (indice, (nome, etichetta)) in NOMI_ONEDRIVE.into_iter().enumerate() {
        let percorso = radice.join(nome);
        let byte = indice + 1;
        fs::create_dir_all(&percorso).unwrap();
        fs::write(percorso.join("file"), &b"abcdef"[..byte]).unwrap();
        testo.push_str(&format!(
            "  {etichetta}: {} (1 file, {byte} B)\n",
            percorso.display()
        ));
        cartelle.push(json!({"nome": nome, "percorso": percorso, "file": 1, "byte": byte}));
    }

    assert_eq!(prova.testo(), testo);
    let mut atteso = riepilogo_vuoto();
    atteso["profili"] = json!([{"nome": "Mario", "radice": radice, "cartelle": cartelle}]);
    assert_eq!(prova.json(), atteso);
    assert_eq!(
        prova.testo_in_inglese(),
        format!(
            concat!(
                "NTFS partition: {}\n",
                "Profile: Mario ({radice})\n",
                "  OneDrive/Desktop: {radice}/OneDrive/Desktop (1 file, 1 B)\n",
                "  OneDrive/Desktop: {radice}/OneDrive/Scrivania (1 file, 2 B)\n",
                "  OneDrive/Documents: {radice}/OneDrive/Documents (1 file, 3 B)\n",
                "  OneDrive/Documents: {radice}/OneDrive/Documenti (1 file, 4 B)\n",
                "  OneDrive/Pictures: {radice}/OneDrive/Pictures (1 file, 5 B)\n",
                "  OneDrive/Pictures: {radice}/OneDrive/Immagini (1 file, 6 B)\n"
            ),
            montaggio.display(),
            radice = radice.display()
        )
    );
}

#[test]
fn trova_elenca_onedrive_anche_con_soli_nomi_italiani() {
    let prova = Prova::nuova("onedrive-nomi-italiani");
    let montaggio = prova.ntfs_montata();
    let radice = montaggio.join("Users/Mario");
    let documenti = radice.join("OneDrive/Documenti");
    let immagini = radice.join("OneDrive/Immagini");
    fs::create_dir_all(&documenti).unwrap();
    fs::create_dir(&immagini).unwrap();
    assert_eq!(
        prova.testo(),
        format!(
            "Partizione NTFS: {}\nProfilo: Mario ({})\n  OneDrive/Documenti: {} (0 file, 0 B)\n  OneDrive/Immagini: {} (0 file, 0 B)\n",
            montaggio.display(),
            radice.display(),
            documenti.display(),
            immagini.display()
        )
    );
}

#[test]
fn segnala_che_non_ci_sono_partizioni_ntfs() {
    let prova = Prova::nuova("ext4");
    prova.scrivi_dischi(json!([{"fstype": "ext4"}]));
    assert_eq!(prova.testo(), "Nessuna partizione NTFS montata.\n");
    assert_eq!(prova.json(), riepilogo_vuoto());
    assert_eq!(prova.testo_in_inglese(), "No mounted NTFS partition.\n");
}

#[test]
fn elenca_i_profili_della_partizione_dati_e_ignora_il_ripristino() {
    let prova = Prova::nuova("dati-e-ripristino");
    let dati = prova.0.join("Dati");
    let ripristino = prova.0.join("Ripristino");
    let lucia = dati.join("Users/Lucia");
    let scrivania = lucia.join("Desktop");
    let scrivania_ripristino = ripristino.join("Users/Mario/Desktop");
    fs::create_dir_all(&scrivania).unwrap();
    fs::create_dir_all(&scrivania_ripristino).unwrap();
    fs::write(scrivania.join("dati.txt"), b"dati").unwrap();
    fs::write(scrivania_ripristino.join("ripristino.txt"), b"ripristino").unwrap();
    prova.scrivi_dischi(json!([{"name": "sda", "children": [
        {"path": "/dev/sda1", "fstype": "ntfs", "mountpoints": [dati]},
        {"path": "/dev/sda2", "fstype": "ntfs", "mountpoints": [ripristino],
         "parttype": TIPO_RIPRISTINO}
    ]}]));

    assert_eq!(
        prova.testo(),
        format!(
            "Partizione NTFS: {}\nProfilo: Lucia ({})\n  Scrivania: {} (1 file, 4 B)\n",
            dati.display(),
            lucia.display(),
            scrivania.display()
        )
    );
    let mut atteso = riepilogo_vuoto();
    atteso["profili"] = json!([{
        "nome": "Lucia", "radice": lucia,
        "cartelle": [{"nome": "Desktop", "percorso": scrivania, "file": 1, "byte": 4}]
    }]);
    assert_eq!(prova.json(), atteso);
}

#[test]
fn ignora_il_solo_ripristino_ntfs_o_bitlocker() {
    let prova = Prova::nuova("solo-ripristino");
    let file = prova.0.join("file-al-posto-del-montaggio");
    fs::write(&file, []).unwrap();
    for (parttype, montaggio) in [
        (TIPO_RIPRISTINO.to_ascii_lowercase(), None),
        (TIPO_RIPRISTINO.to_owned(), Some(&file)),
    ] {
        for fstype in ["ntfs", "bitlocker"] {
            prova.scrivi_dischi(json!([{"name": "sda", "children": [{
                "path": "/dev/sda1", "fstype": fstype, "parttype": parttype,
                "mountpoints": [montaggio]
            }]}]));
            assert_eq!(prova.testo(), "Nessuna partizione NTFS montata.\n");
            assert_eq!(prova.json(), riepilogo_vuoto());
        }
    }
}

#[test]
fn visita_il_figlio_ntfs_del_ripristino() {
    let prova = Prova::nuova("figlio-del-ripristino");
    prova.scrivi_dischi(json!([{
        "fstype": "ntfs", "parttype": TIPO_RIPRISTINO,
        "children": [{"path": "/dev/sda2", "fstype": "ntfs"}]
    }]));
    let mut atteso = riepilogo_vuoto();
    atteso["ntfs_non_montate"] = json!([{"percorso": "/dev/sda2", "etichetta": null}]);
    assert_eq!(prova.json(), atteso);
}

#[test]
fn trova_il_profilo_su_bitlocker_aperta_e_montata() {
    let prova = Prova::nuova("bitlocker-montata");
    let montaggio = prova.0.join("Windows");
    let mario = montaggio.join("Users/Mario");
    fs::create_dir_all(&mario).unwrap();
    prova.scrivi_dischi(json!([{
        "path": "/dev/sdb", "fstype": "BitLocker", "mountpoints": [null],
        "children": [{
            "path": "/dev/mapper/bitlk-1", "fstype": "ntfs", "mountpoints": [montaggio]
        }]
    }]));
    assert_eq!(
        prova.testo(),
        format!(
            "Partizione NTFS: {}\nProfilo: Mario ({})\n",
            montaggio.display(),
            mario.display()
        )
    );
    let mut atteso = riepilogo_vuoto();
    atteso["profili"] = json!([{"nome": "Mario", "radice": mario, "cartelle": []}]);
    assert_eq!(prova.json(), atteso);
}

#[test]
fn trova_bitlocker_aperta_ma_non_montata_come_ntfs() {
    let prova = Prova::nuova("bitlocker-non-montata");
    prova.scrivi_dischi(json!([{
        "path": "/dev/sdb", "fstype": "BitLocker", "mountpoints": [null],
        "children": [{
            "path": "/dev/mapper/bitlk-1", "fstype": "ntfs", "mountpoints": [null]
        }]
    }]));
    assert_eq!(
        prova.testo(),
        concat!(
            "Nessuna partizione NTFS montata.\n",
            "Partizione NTFS non montata: /dev/mapper/bitlk-1\n",
            "  Aprila in Dolphin oppure montala in sola lettura con: udisksctl mount -b /dev/mapper/bitlk-1 -o ro\n"
        )
    );
    let mut atteso = riepilogo_vuoto();
    atteso["ntfs_non_montate"] = json!([{"percorso": "/dev/mapper/bitlk-1", "etichetta": null}]);
    assert_eq!(prova.json(), atteso);
}

#[test]
fn consiglia_come_aprire_ntfs_non_montata_e_bitlocker() {
    let prova = Prova::nuova("consigli");
    prova.scrivi_dischi(json!([
        {"fstype": "ntfs", "path": "/dev/nvme0n1p3", "name": "nvme0n1p3", "label": " Windows ",
         "mountpoints": [null, ""]},
        {"fstype": "bitlocker", "path": "/dev/nvme0n1p4", "mountpoints": ["/cifrata"], "children": []}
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
    assert_eq!(
        prova.testo_in_inglese(),
        concat!(
            "No mounted NTFS partition.\n",
            "NTFS partition not mounted: /dev/nvme0n1p3\n",
            "  Open it in Dolphin or mount it read-only with: udisksctl mount -b /dev/nvme0n1p3 -o ro\n",
            "BitLocker partition: /dev/nvme0n1p4\n",
            "  Unlock it in Dolphin with the password or recovery key.\n"
        )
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

    let mut comando = prova.comando();
    comando
        .env("TUMAS_LINGUA", "en")
        .env("TUMAS_LSBLK_USCITA", "1");
    let output_inglese = esegui(&mut comando);
    assert!(output_inglese.stdout.is_empty());
    let avviso_inglese = b"Warning: cannot read the disks: ";
    assert!(output_inglese.stderr.starts_with(avviso_inglese));

    let output_inglese = esegui(comando.arg("--json"));
    assert!(output_inglese.stderr.starts_with(avviso_inglese));
    assert_eq!(output_inglese.stdout, output.stdout);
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
            {"fstype": "BITLOCKER", "children": [{"fstype": "NTFS", "name": "dm-0"}]},
            {"fstype": "BITLOCKER"}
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
    assert!(
        prova
            .testo_in_inglese()
            .contains("BitLocker partition: unknown\n")
    );
    let italiano = esegui(prova.comando().arg("--json"));
    let inglese = esegui(prova.comando().env("TUMAS_LINGUA", "en").arg("--json"));
    assert_eq!(inglese.stdout, italiano.stdout);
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

    let output = esegui(prova.comando().env("TUMAS_LINGUA", "en"));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "NTFS partition: {}\nNTFS partition: {}\nNo Windows user profile found.\nRead errors: 1\n",
            file.display(),
            montaggio.display()
        )
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!(
            "Warning: cannot read \"{}\": {messaggio}\n",
            percorso.display()
        )
    );
    let output = esegui(prova.comando().env("TUMAS_LINGUA", "en").arg("--json"));
    assert!(output.stderr.is_empty(), "{output:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        atteso
    );
}

const XDG_USER_DIR: &str = r#"#!/bin/sh
{
    printf '%s\n' '---'
    printf '%s\n' "$@"
} >> "$TUMAS_ARGOMENTI_XDG"
if [ -n "$TUMAS_XDG_USCITA" ]; then
    exit "$TUMAS_XDG_USCITA"
fi
if [ "$1" = "$TUMAS_XDG_CHIAVE_ASSENTE" ]; then
    printf ' %s \n' "$HOME"
    exit 0
fi
case "$1" in
    DESKTOP) nome=Scrivania ;;
    DOCUMENTS) nome=Documenti ;;
    PICTURES) nome=Immagini ;;
    MUSIC) nome=Musica ;;
    VIDEOS) nome=Video ;;
    DOWNLOAD) nome=Scaricati ;;
    *) exit 1 ;;
esac
printf '%s/%s-XDG\n' "$HOME" "$nome"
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

const CARTELLE_COPIA: [(&str, &str); 6] = [
    ("Desktop", "Scrivania"),
    ("Documents", "Documenti"),
    ("Pictures", "Immagini"),
    ("Music", "Musica"),
    ("Videos", "Video"),
    ("Downloads", "Scaricati"),
];

struct ProvaCopia {
    temporanea: Prova,
    home: PathBuf,
    profilo: PathBuf,
}

impl ProvaCopia {
    fn nuova(nome: &str) -> Self {
        let temporanea = Prova::nuova(nome);
        let home = temporanea.0.join("Home");
        let profilo = temporanea.0.join("Profilo");
        fs::create_dir(&home).unwrap();
        fs::create_dir(&profilo).unwrap();
        let prova = Self {
            temporanea,
            home,
            profilo,
        };
        prova.script("xdg-user-dir", XDG_USER_DIR);
        prova.script("df", DF);
        prova
    }

    fn script(&self, nome: &str, contenuto: &str) -> PathBuf {
        let percorso = self.temporanea.0.join(nome);
        comune::crea_programma(&percorso, contenuto);
        percorso
    }

    fn comando(&self) -> Command {
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .args(["migrate", "copy"])
            .env("TUMAS_LINGUA", "it")
            .env("HOME", &self.home)
            .env("TUMAS_XDG_USER_DIR", self.temporanea.0.join("xdg-user-dir"))
            .env(
                "TUMAS_ARGOMENTI_XDG",
                self.temporanea.0.join("argomenti-xdg"),
            )
            .env("TUMAS_DF", self.temporanea.0.join("df"))
            .env("TUMAS_ARGOMENTI_DF", self.temporanea.0.join("argomenti-df"))
            .env("TUMAS_DF_DISPONIBILI", "1000000000")
            .env_remove("TUMAS_XDG_USCITA")
            .env_remove("TUMAS_XDG_CHIAVE_ASSENTE")
            .env_remove("TUMAS_DF_USCITA");
        comando
    }

    fn copia(&self) -> Command {
        let mut comando = self.comando();
        comando.arg("--from").arg(&self.profilo);
        comando
    }

    fn scrivi(&self, nome: &str, contenuto: &[u8]) -> PathBuf {
        let percorso = self.profilo.join(nome);
        fs::create_dir_all(percorso.parent().unwrap()).unwrap();
        fs::write(&percorso, contenuto).unwrap();
        percorso
    }

    fn destinazione(&self, nome: &str) -> PathBuf {
        self.home.join(format!("{nome}-XDG"))
    }

    fn profilo_completo(&self) {
        for (sorgente, _) in CARTELLE_COPIA {
            self.scrivi(&format!("{sorgente}/Sotto/file"), b"abc");
        }
        self.scrivi("Desktop/vuoto", b"");
        fs::create_dir(self.profilo.join("Documents/Vuota")).unwrap();
    }

    fn profilo_con_onedrive(&self) {
        self.scrivi("Desktop/file-desktop", b"abc");
        self.scrivi("OneDrive/Desktop/file-onedrive", b"defg");
        fs::create_dir(self.profilo.join("OneDrive/Documents")).unwrap();
        fs::create_dir(self.profilo.join("OneDrive/Pictures")).unwrap();
    }

    fn avviso_onedrive(&self, elenco: &str) -> String {
        format!(
            "Attenzione: le cartelle di OneDrive non vengono copiate: {elenco}\nCopiale a mano con Dolphin da {}\n",
            self.profilo.join("OneDrive").display()
        )
    }
}

fn json_copia(comando: &mut Command) -> Value {
    let output = esegui(comando.arg("--json"));
    assert!(output.stderr.is_empty(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn conteggi(copiati: u64, gia_presenti: u64, saltati: u64, byte: u64, prova: bool) -> Value {
    json!({
        "copiati": copiati,
        "gia_presenti": gia_presenti,
        "saltati": saltati,
        "errori": 0,
        "byte": byte,
        "prova": prova,
        "onedrive_non_copiate": []
    })
}

fn errore_copia(comando: &mut Command) -> String {
    let output = comando.output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

fn imposta_data(percorso: &Path, secondi: u64) -> SystemTime {
    let data = SystemTime::UNIX_EPOCH + Duration::from_secs(secondi);
    File::options()
        .write(true)
        .open(percorso)
        .unwrap()
        .set_times(FileTimes::new().set_modified(data))
        .unwrap();
    data
}

#[test]
fn copia_tutte_le_cartelle_e_controlla_lo_spazio() {
    let prova = ProvaCopia::nuova("copia-completa");
    prova.profilo_completo();
    assert_eq!(json_copia(&mut prova.copia()), conteggi(7, 0, 0, 18, false));
    for (_, nome) in CARTELLE_COPIA {
        let destinazione = prova.destinazione(nome);
        assert_eq!(fs::read(destinazione.join("Sotto/file")).unwrap(), b"abc");
    }
    assert_eq!(
        fs::read(prova.destinazione("Scrivania").join("vuoto")).unwrap(),
        b""
    );
    assert!(prova.destinazione("Documenti").join("Vuota").is_dir());
    assert_eq!(
        fs::read_to_string(prova.temporanea.0.join("argomenti-df")).unwrap(),
        format!(
            "---\n--output=avail\n-B1\n{}\n",
            prova.destinazione("Scrivania").display()
        )
    );
    assert_eq!(
        fs::read_to_string(prova.temporanea.0.join("argomenti-xdg")).unwrap(),
        "---\nDESKTOP\n---\nDOCUMENTS\n---\nPICTURES\n---\nMUSIC\n---\nVIDEOS\n---\nDOWNLOAD\n"
    );
}

#[test]
fn copia_non_eredita_i_permessi_della_sorgente() {
    let prova = ProvaCopia::nuova("copia-permessi");
    let sorgente = prova.scrivi("Desktop/documento", b"abc");
    fs::set_permissions(&sorgente, fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(json_copia(&mut prova.copia()), conteggi(1, 0, 0, 3, false));
    let modo = fs::metadata(prova.destinazione("Scrivania").join("documento"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(modo & 0o111, 0);
    assert_eq!(modo & 0o002, 0);
}

#[test]
fn conserva_la_data_di_modifica() {
    let prova = ProvaCopia::nuova("copia-data");
    let sorgente = prova.scrivi("Desktop/file", b"abc");
    let data = imposta_data(&sorgente, 1_234_567_890);
    let output = esegui(&mut prova.copia());
    assert_eq!(
        output.stdout,
        "Copiati: 1 file, 3 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n".as_bytes()
    );
    assert!(output.stderr.is_empty());
    let effettiva = fs::metadata(prova.destinazione("Scrivania").join("file"))
        .unwrap()
        .modified()
        .unwrap();
    assert!(
        data.duration_since(effettiva)
            .unwrap_or_else(|errore| errore.duration())
            < Duration::from_secs(1)
    );
}

#[test]
fn copia_unendo_cartelle_e_preserva_i_file_esistenti() {
    let prova = ProvaCopia::nuova("copia-esistenti");
    prova.scrivi("Desktop/Sotto/file", b"sorgente");
    prova.scrivi("Desktop/Sotto/nuovo", b"abc");
    prova.scrivi("Desktop/occupato", b"abc");
    prova.scrivi("Desktop/bloccata/file", b"abc");
    let destinazione = prova.destinazione("Scrivania");
    fs::create_dir_all(destinazione.join("Sotto")).unwrap();
    fs::create_dir(destinazione.join("occupato")).unwrap();
    fs::write(destinazione.join("bloccata"), b"esistente").unwrap();
    let esistente = destinazione.join("Sotto/file");
    fs::write(&esistente, b"esistente").unwrap();
    imposta_data(&esistente, 1_000_000_000);
    let data = fs::metadata(&esistente).unwrap().modified().unwrap();
    assert_eq!(json_copia(&mut prova.copia()), conteggi(1, 1, 2, 3, false));
    assert_eq!(fs::read(&esistente).unwrap(), b"esistente");
    assert_eq!(fs::metadata(esistente).unwrap().modified().unwrap(), data);
    assert_eq!(fs::read(destinazione.join("Sotto/nuovo")).unwrap(), b"abc");
}

#[test]
fn copia_salta_collegamenti_e_file_speciali() {
    let prova = ProvaCopia::nuova("copia-speciali");
    let file = prova.scrivi("Desktop/reale", b"abc");
    let desktop = file.parent().unwrap();
    symlink(&file, desktop.join("collegamento-file")).unwrap();
    symlink(&prova.home, desktop.join("collegamento-cartella")).unwrap();
    symlink(desktop, prova.profilo.join("Pictures")).unwrap();
    esegui(Command::new("mkfifo").arg(desktop.join("fifo")));
    assert_eq!(json_copia(&mut prova.copia()), conteggi(1, 0, 3, 3, false));
    let voci: Vec<_> = fs::read_dir(prova.destinazione("Scrivania"))
        .unwrap()
        .map(|voce| voce.unwrap().file_name())
        .collect();
    assert_eq!(voci, ["reale"]);
    assert!(!prova.destinazione("Immagini").exists());
}

#[test]
fn copia_salta_i_file_di_sistema_di_windows() {
    let prova = ProvaCopia::nuova("copia-file-windows");
    for nome in ["desktop.ini", "DESKTOP.INI", "Thumbs.db", "thumbs.DB"] {
        prova.scrivi(&format!("Desktop/{nome}"), b"abc");
    }
    assert_eq!(json_copia(&mut prova.copia()), conteggi(0, 0, 4, 0, false));
    assert_eq!(
        fs::read_dir(prova.destinazione("Scrivania"))
            .unwrap()
            .count(),
        0
    );
    assert!(!prova.temporanea.0.join("argomenti-df").exists());
}

#[test]
fn prova_di_copia_produce_riepiloghi_senza_scrivere() {
    let prova = ProvaCopia::nuova("copia-prova");
    prova.profilo_completo();
    let output = esegui(prova.copia().arg("--dry-run"));
    assert_eq!(
        output.stdout,
        "Prova: nessun file viene scritto.\nDa copiare: 7 file, 18 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n".as_bytes()
    );
    assert!(output.stderr.is_empty());
    assert_eq!(
        json_copia(prova.copia().arg("--dry-run")),
        conteggi(7, 0, 0, 18, true)
    );
    assert_eq!(fs::read_dir(&prova.home).unwrap().count(), 0);
    assert!(!prova.temporanea.0.join("argomenti-df").exists());
}

#[test]
fn copia_avvisa_e_lascia_i_file_di_onedrive_nel_profilo() {
    let prova = ProvaCopia::nuova("copia-onedrive");
    prova.profilo_con_onedrive();
    let output = esegui(&mut prova.copia());
    let avviso = prova.avviso_onedrive("OneDrive/Scrivania, OneDrive/Documenti, OneDrive/Immagini");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("Copiati: 1 file, 3 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n{avviso}")
    );
    assert!(output.stderr.is_empty());
    let scrivania = prova.destinazione("Scrivania");
    assert_eq!(fs::read(scrivania.join("file-desktop")).unwrap(), b"abc");
    assert!(!scrivania.join("file-onedrive").exists());
    assert!(!prova.home.join("OneDrive").exists());
    assert_eq!(fs::read_dir(&prova.home).unwrap().count(), 1);

    let mut atteso = conteggi(0, 1, 0, 0, false);
    atteso["onedrive_non_copiate"] = json!([
        prova.profilo.join("OneDrive/Desktop"),
        prova.profilo.join("OneDrive/Documents"),
        prova.profilo.join("OneDrive/Pictures")
    ]);
    assert_eq!(json_copia(&mut prova.copia()), atteso);
}

#[test]
fn prova_di_copia_avvisa_per_onedrive_senza_scrivere() {
    let prova = ProvaCopia::nuova("copia-prova-onedrive");
    prova.profilo_con_onedrive();
    let output = esegui(prova.copia().arg("--dry-run"));
    let avviso = prova.avviso_onedrive("OneDrive/Scrivania, OneDrive/Documenti, OneDrive/Immagini");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "Prova: nessun file viene scritto.\nDa copiare: 1 file, 3 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n{avviso}"
        )
    );
    assert!(output.stderr.is_empty());
    assert_eq!(fs::read_dir(&prova.home).unwrap().count(), 0);
    assert!(!prova.temporanea.0.join("argomenti-df").exists());
}

#[test]
fn copia_avvisa_solo_per_le_cartelle_onedrive_selezionate() {
    let prova = ProvaCopia::nuova("copia-selezione-onedrive");
    prova.profilo_con_onedrive();
    let onedrive = prova.profilo.join("OneDrive");
    for (selezione, elenco, percorsi, atteso) in [
        (
            "documents,pictures",
            "OneDrive/Documenti, OneDrive/Immagini",
            vec![onedrive.join("Documents"), onedrive.join("Pictures")],
            conteggi(0, 0, 0, 0, true),
        ),
        (
            "pictures,documents",
            "OneDrive/Documenti, OneDrive/Immagini",
            vec![onedrive.join("Documents"), onedrive.join("Pictures")],
            conteggi(0, 0, 0, 0, true),
        ),
        (
            "desktop",
            "OneDrive/Scrivania",
            vec![onedrive.join("Desktop")],
            conteggi(1, 0, 0, 3, true),
        ),
    ] {
        let argomenti = ["--dry-run", "--folders", selezione];
        let output = esegui(prova.copia().args(argomenti));
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .ends_with(&prova.avviso_onedrive(elenco))
        );
        assert!(output.stderr.is_empty());
        let mut atteso = atteso;
        atteso["onedrive_non_copiate"] = json!(percorsi);
        assert_eq!(json_copia(prova.copia().args(argomenti)), atteso);
    }

    let argomenti = ["--folders", "music,videos,downloads"];
    let output = esegui(prova.copia().args(argomenti));
    assert_eq!(
        output.stdout,
        "Copiati: 0 file, 0 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n".as_bytes()
    );
    assert!(output.stderr.is_empty());
    assert_eq!(
        json_copia(prova.copia().args(argomenti)),
        conteggi(0, 0, 0, 0, false)
    );
}

#[test]
fn copia_avvisa_una_volta_per_documents_e_documenti_di_onedrive() {
    let prova = ProvaCopia::nuova("copia-onedrive-due-nomi");
    let inglese = prova.scrivi("OneDrive/Documents/file-inglese", b"abc");
    let italiano = prova.scrivi("OneDrive/Documenti/file-italiano", b"def");
    let output = esegui(&mut prova.copia());
    let avviso = prova.avviso_onedrive("OneDrive/Documenti");
    assert!(output.stdout.ends_with(avviso.as_bytes()));
    assert!(output.stderr.is_empty());
    let mut atteso = conteggi(0, 0, 0, 0, false);
    atteso["onedrive_non_copiate"] = json!([inglese.parent().unwrap(), italiano.parent().unwrap()]);
    assert_eq!(json_copia(&mut prova.copia()), atteso);
    assert!(inglese.is_file());
    assert!(italiano.is_file());
    assert_eq!(fs::read_dir(&prova.home).unwrap().count(), 0);
}

#[test]
fn copia_avvisa_per_tutti_i_nomi_di_onedrive_in_ordine() {
    let prova = ProvaCopia::nuova("copia-onedrive-tutti-i-nomi");
    let percorsi = NOMI_ONEDRIVE.map(|(nome, _)| prova.profilo.join(nome));
    for percorso in &percorsi {
        fs::create_dir_all(percorso).unwrap();
    }
    let output = esegui(&mut prova.copia());
    let avviso = prova.avviso_onedrive("OneDrive/Scrivania, OneDrive/Documenti, OneDrive/Immagini");
    assert!(output.stdout.ends_with(avviso.as_bytes()));
    assert!(output.stderr.is_empty());
    assert_eq!(
        testo_copia(prova.copia().env("TUMAS_LINGUA", "en")),
        format!(
            "Copied: 0 files, 0 B\nAlready present: 0\nSkipped: 0\nErrors: 0\n\
             Warning: OneDrive folders are not copied: OneDrive/Desktop, OneDrive/Documents, OneDrive/Pictures\n\
             Copy them manually with Dolphin from {}\n",
            prova.profilo.join("OneDrive").display()
        )
    );
    let mut atteso = conteggi(0, 0, 0, 0, false);
    atteso["onedrive_non_copiate"] = json!(percorsi);
    assert_eq!(json_copia(&mut prova.copia()), atteso);
}

#[test]
fn copia_filtra_entrambi_i_nomi_di_onedrive_per_cartella() {
    let prova = ProvaCopia::nuova("copia-onedrive-filtro-due-nomi");
    let percorsi = NOMI_ONEDRIVE.map(|(nome, _)| prova.profilo.join(nome));
    for percorso in &percorsi {
        fs::create_dir_all(percorso).unwrap();
    }
    for (selezione, elenco, percorsi) in [
        ("documents", "OneDrive/Documenti", &percorsi[2..4]),
        ("desktop", "OneDrive/Scrivania", &percorsi[0..2]),
        ("pictures", "OneDrive/Immagini", &percorsi[4..6]),
    ] {
        let argomenti = ["--folders", selezione];
        let output = esegui(prova.copia().args(argomenti));
        let avviso = prova.avviso_onedrive(elenco);
        assert!(output.stdout.ends_with(avviso.as_bytes()));
        assert!(output.stderr.is_empty());
        let mut atteso = conteggi(0, 0, 0, 0, false);
        atteso["onedrive_non_copiate"] = json!(percorsi);
        assert_eq!(json_copia(prova.copia().args(argomenti)), atteso);
    }
    let argomenti = ["--folders", "music,videos,downloads"];
    let output = esegui(prova.copia().args(argomenti));
    assert!(output.stderr.is_empty());
    let testo = "Copiati: 0 file, 0 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n";
    assert_eq!(output.stdout, testo.as_bytes());
    assert_eq!(
        json_copia(prova.copia().args(argomenti)),
        conteggi(0, 0, 0, 0, false)
    );
}

#[test]
fn copia_ignora_onedrive_assente_e_i_collegamenti_simbolici() {
    let assente = ProvaCopia::nuova("copia-onedrive-assente");
    let collegato = ProvaCopia::nuova("copia-onedrive-collegato");
    let sottocartella_collegata = ProvaCopia::nuova("copia-onedrive-sottocartella-collegata");
    let esterna = collegato.temporanea.0.join("Esterna");
    fs::create_dir_all(esterna.join("Desktop")).unwrap();
    symlink(&esterna, collegato.profilo.join("OneDrive")).unwrap();
    let onedrive = sottocartella_collegata.profilo.join("OneDrive");
    fs::create_dir(&onedrive).unwrap();
    symlink(esterna.join("Desktop"), onedrive.join("Desktop")).unwrap();

    for prova in [assente, collegato, sottocartella_collegata] {
        let output = esegui(&mut prova.copia());
        assert_eq!(
            output.stdout,
            "Copiati: 0 file, 0 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n".as_bytes()
        );
        assert!(output.stderr.is_empty());
        assert_eq!(json_copia(&mut prova.copia()), conteggi(0, 0, 0, 0, false));
    }
}

#[test]
fn copia_conta_gli_errori_di_lettura_di_onedrive_solo_se_selezionato() {
    let prova = ProvaCopia::nuova("copia-onedrive-errore");
    let onedrive = prova.profilo.join("OneDrive");
    let scrivania = onedrive.join("Desktop");
    fs::create_dir_all(&scrivania).unwrap();
    fs::set_permissions(&onedrive, fs::Permissions::from_mode(0o600)).unwrap();
    let lettura = fs::symlink_metadata(&scrivania);
    let output = prova.copia().args(["--folders", "desktop"]).output();
    let altra_selezione = prova
        .copia()
        .args(["--folders", "music,videos,downloads"])
        .output();
    fs::set_permissions(&onedrive, fs::Permissions::from_mode(0o700)).unwrap();

    let altra_selezione = altra_selezione.unwrap();
    assert_eq!(
        altra_selezione.status.code(),
        Some(0),
        "{altra_selezione:?}"
    );
    assert!(altra_selezione.stderr.is_empty());

    // Un processo con privilegi può accedere anche senza il permesso di ricerca.
    let Err(errore) = lettura else { return };
    assert_eq!(errore.kind(), std::io::ErrorKind::PermissionDenied);
    let output = output.unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        output.stdout,
        "Copiati: 0 file, 0 B\nGià presenti: 0\nSaltati: 0\nErrori: 1\n".as_bytes()
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!(
            "Avviso: impossibile leggere «{}»: {errore}\n",
            scrivania.display()
        )
    );
}

#[test]
fn copia_si_ferma_se_manca_spazio_per_le_cartelle_sullo_stesso_dispositivo() {
    let prova = ProvaCopia::nuova("copia-spazio");
    prova.scrivi("Desktop/file", b"abc");
    prova.scrivi("Documents/file", b"abc");
    for disponibili in ["0", "4"] {
        let errore = errore_copia(prova.copia().env("TUMAS_DF_DISPONIBILI", disponibili));
        assert_eq!(
            errore,
            format!(
                "Spazio insufficiente in «{}»: servono 6 B, disponibili {disponibili} B.\n",
                prova.destinazione("Scrivania").display()
            )
        );
        assert_eq!(
            errore_copia(
                prova
                    .copia()
                    .env("TUMAS_LINGUA", "en")
                    .env("TUMAS_DF_DISPONIBILI", disponibili)
            ),
            format!(
                "Insufficient space in \"{}\": 6 B required, {disponibili} B available.\n",
                prova.destinazione("Scrivania").display()
            )
        );
        for nome in ["Scrivania", "Documenti"] {
            assert!(!prova.destinazione(nome).join("file").exists());
        }
    }
}

#[test]
fn copia_si_ferma_se_df_fallisce_o_risponde_male() {
    let prova = ProvaCopia::nuova("copia-df-fallisce");
    prova.scrivi("Desktop/file", b"abc");
    let destinazione = prova.destinazione("Scrivania");
    for (variabile, valore, motivo, motivo_inglese) in [
        (
            "TUMAS_DF_USCITA",
            "1",
            "df è uscito con codice 1.",
            "df exited with code 1.",
        ),
        (
            "TUMAS_DF_DISPONIBILI",
            "testo",
            "risposta di df non valida: «testo».",
            "invalid df response: \"testo\".",
        ),
    ] {
        let errore = errore_copia(prova.copia().env(variabile, valore));
        assert_eq!(
            errore,
            format!(
                "Impossibile controllare lo spazio libero in «{}»: {motivo}\n",
                destinazione.display()
            )
        );
        assert_eq!(
            errore_copia(
                prova
                    .copia()
                    .env("TUMAS_LINGUA", "en")
                    .env(variabile, valore)
            ),
            format!(
                "Cannot check free space in \"{}\": {motivo_inglese}\n",
                destinazione.display()
            )
        );
        assert!(!destinazione.join("file").exists());
    }
}

#[test]
fn copia_solo_le_cartelle_selezionate_e_presenti() {
    let prova = ProvaCopia::nuova("copia-selezione");
    for nome in ["Desktop", "Documents", "Pictures"] {
        prova.scrivi(&format!("{nome}/file"), b"abc");
    }
    let selezione = "documents,pictures";
    assert_eq!(
        json_copia(prova.copia().args(["--folders", selezione])),
        conteggi(2, 0, 0, 6, false)
    );
    assert!(!prova.destinazione("Scrivania").exists());
    for nome in ["Documenti", "Immagini"] {
        assert_eq!(
            fs::read(prova.destinazione(nome).join("file")).unwrap(),
            b"abc"
        );
    }
    fs::remove_dir_all(prova.profilo.join("Pictures")).unwrap();
    assert_eq!(
        json_copia(
            prova
                .copia()
                .args(["--folders", " pictures, documents ,, documents "])
        ),
        conteggi(0, 1, 0, 0, false)
    );
}

#[test]
fn copia_rifiuta_una_selezione_non_valida_o_vuota() {
    let prova = ProvaCopia::nuova("copia-selezione-errata");
    for (elenco, valore) in [
        ("documents,altro", "altro"),
        (" , , ", " , , "),
        ("scrivania", "scrivania"),
        ("documenti", "documenti"),
        ("immagini", "immagini"),
        ("musica", "musica"),
        ("video", "video"),
        ("scaricati", "scaricati"),
    ] {
        let errore = errore_copia(prova.copia().args(["--folders", elenco]));
        assert_eq!(
            errore,
            format!(
                "Cartella non valida: «{valore}». Valori ammessi: desktop, documents, pictures, music, videos, downloads.\n"
            )
        );
        assert_eq!(
            errore_copia(
                prova
                    .copia()
                    .env("TUMAS_LINGUA", "en")
                    .args(["--folders", elenco])
            ),
            format!(
                "Invalid folder: \"{valore}\". Allowed values: desktop, documents, pictures, music, videos, downloads.\n"
            )
        );
    }
}

#[test]
fn copia_richiede_una_cartella_di_partenza() {
    let prova = ProvaCopia::nuova("copia-partenza-errata");
    assert_eq!(
        errore_copia(&mut prova.comando()),
        "Uso: tumas migrate copy --from PROFILE [--onedrive] [--folders LIST] [--dry-run] [--json]\n"
    );
    let assente = prova.profilo.join("assente");
    assert_eq!(
        errore_copia(prova.comando().arg("--from").arg(&assente)),
        format!("Cartella non trovata: {}.\n", assente.display())
    );
    assert_eq!(
        errore_copia(
            prova
                .comando()
                .env("TUMAS_LINGUA", "en")
                .arg("--from")
                .arg(&assente)
        ),
        format!("Folder not found: {}.\n", assente.display())
    );
    let file = prova.scrivi("file", b"abc");
    assert_eq!(
        errore_copia(prova.comando().arg("--from").arg(&file)),
        format!("Non è una cartella: {}.\n", file.display())
    );
}

#[test]
fn copia_rifiuta_destinazioni_interne_anche_con_un_alias() {
    let prova = ProvaCopia::nuova("copia-dentro-sorgente");
    fs::create_dir(prova.home.join("Desktop")).unwrap();
    fs::write(prova.home.join("Desktop/file"), b"abc").unwrap();
    let alias = prova.temporanea.0.join("Alias");
    symlink(&prova.home, &alias).unwrap();
    for home in [&prova.home, &alias] {
        let errore = errore_copia(
            prova
                .comando()
                .env("HOME", home)
                .arg("--from")
                .arg(&prova.home),
        );
        assert_eq!(
            errore,
            format!(
                "La destinazione «{}» è dentro la cartella di partenza «{}».\n",
                home.join("Scrivania-XDG").display(),
                prova.home.display()
            )
        );
    }
    assert_eq!(fs::read_dir(&prova.home).unwrap().count(), 1);
    assert!(!prova.temporanea.0.join("argomenti-df").exists());
}

#[test]
fn copia_ripiega_sui_nomi_di_home_senza_xdg() {
    let prova = ProvaCopia::nuova("copia-ripiego");
    prova.profilo_completo();
    assert_eq!(
        json_copia(prova.copia().env("TUMAS_XDG_USCITA", "1")),
        conteggi(7, 0, 0, 18, false)
    );
    for (_, nome) in CARTELLE_COPIA {
        assert_eq!(
            fs::read(prova.home.join(nome).join("Sotto/file")).unwrap(),
            b"abc"
        );
        assert!(!prova.destinazione(nome).exists());
    }
}

#[test]
fn copia_ripiega_solo_per_la_chiave_xdg_che_restituisce_home() {
    let prova = ProvaCopia::nuova("copia-ripiego-singolo");
    prova.scrivi("Desktop/file", b"abc");
    prova.scrivi("Documents/file", b"def");
    assert_eq!(
        json_copia(prova.copia().env("TUMAS_XDG_CHIAVE_ASSENTE", "DESKTOP")),
        conteggi(2, 0, 0, 6, false)
    );
    assert_eq!(fs::read(prova.home.join("Scrivania/file")).unwrap(), b"abc");
    assert_eq!(
        fs::read(prova.destinazione("Documenti").join("file")).unwrap(),
        b"def"
    );
}

#[test]
fn seconda_copia_lascia_i_file_invariati() {
    let prova = ProvaCopia::nuova("copia-seconda");
    prova.profilo_completo();
    assert_eq!(json_copia(&mut prova.copia()), conteggi(7, 0, 0, 18, false));
    let registro = prova.temporanea.0.join("argomenti-df");
    let chiamate = fs::read(&registro).unwrap();
    assert_eq!(json_copia(&mut prova.copia()), conteggi(0, 7, 0, 0, false));
    assert_eq!(fs::read(registro).unwrap(), chiamate);
    for (_, nome) in CARTELLE_COPIA {
        assert_eq!(
            fs::read(prova.destinazione(nome).join("Sotto/file")).unwrap(),
            b"abc"
        );
    }
}

#[test]
fn continua_dopo_un_errore_e_preserva_un_file_comparso_dopo_il_piano() {
    let prova = ProvaCopia::nuova("copia-cambiamenti");
    let sparito = prova.scrivi("Desktop/sparito", b"abc");
    prova.scrivi("Desktop/esistente", b"abc");
    prova.scrivi("Documents/file", b"dopo");
    let destinazione = prova.destinazione("Scrivania");
    let df = prova.script(
        "df-modifica",
        r#"#!/bin/sh
if [ "$3" = "$DESTINAZIONE" ]; then
    rm "$SORGENTE"
    printf 'esistente' > "$3/esistente"
fi
printf 'Avail\n1000000000\n'
"#,
    );
    let output = prova
        .copia()
        .arg("--json")
        .env("TUMAS_DF", df)
        .env("SORGENTE", &sparito)
        .env("DESTINAZIONE", &destinazione)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let mut atteso = conteggi(1, 1, 0, 4, false);
    atteso["errori"] = json!(1);
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        atteso
    );
    let errore = String::from_utf8(output.stderr).unwrap();
    assert!(errore.starts_with(&format!(
        "Avviso: impossibile copiare «{}» in «{}»: ",
        sparito.display(),
        destinazione.join("sparito").display()
    )));
    assert_eq!(
        fs::read(destinazione.join("esistente")).unwrap(),
        b"esistente"
    );
    assert_eq!(fs::read_dir(&destinazione).unwrap().count(), 1);
    assert_eq!(
        fs::read(prova.destinazione("Documenti").join("file")).unwrap(),
        b"dopo"
    );
}

fn copia_onedrive(prova: &ProvaCopia) -> Command {
    let mut comando = prova.copia();
    comando.arg("--onedrive");
    comando
}

fn conteggi_onedrive(mut atteso: Value, solo_cloud: &[&Path], omonimi: &[&Path]) -> Value {
    atteso["onedrive_solo_cloud"] = json!(solo_cloud);
    atteso["onedrive_omonimi"] = json!(omonimi);
    atteso
}

fn file_sparso(prova: &ProvaCopia, nome: &str) -> PathBuf {
    use std::os::unix::fs::MetadataExt;

    let percorso = prova.scrivi(nome, b"");
    let file = File::create(&percorso).unwrap();
    file.set_len(65536).unwrap();
    assert_eq!(
        file.metadata().unwrap().blocks(),
        0,
        "Il file system di prova non supporta file sparsi senza blocchi occupati"
    );
    percorso
}

fn testo_copia(comando: &mut Command) -> String {
    let output = esegui(comando);
    assert!(output.stderr.is_empty(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn copia_stampa_il_riepilogo_in_inglese() {
    let prova = ProvaCopia::nuova("copia-riepilogo-inglese");
    let destinazione = prova.destinazione("Scrivania");
    fs::create_dir(&destinazione).unwrap();
    fs::write(destinazione.join("presente"), b"a").unwrap();
    for nome in ["presente", "nuovo", "altro", "desktop.ini"] {
        prova.scrivi(&format!("Desktop/{nome}"), b"a");
    }

    assert_eq!(
        testo_copia(prova.copia().env("TUMAS_LINGUA", "en").arg("--dry-run")),
        "Dry run: no files are written.\nTo copy: 2 files, 2 B\nAlready present: 1\nSkipped: 1\nErrors: 0\n"
    );
    assert_eq!(fs::read_dir(&destinazione).unwrap().count(), 1);
    assert!(!prova.temporanea.0.join("argomenti-df").exists());
    assert_eq!(
        testo_copia(prova.copia().env("TUMAS_LINGUA", "en")),
        "Copied: 2 files, 2 B\nAlready present: 1\nSkipped: 1\nErrors: 0\n"
    );

    prova.scrivi("Desktop/ultimo", b"a");
    assert_eq!(
        testo_copia(prova.copia().env("TUMAS_LINGUA", "en").arg("--dry-run")),
        "Dry run: no files are written.\nTo copy: 1 file, 1 B\nAlready present: 3\nSkipped: 1\nErrors: 0\n"
    );
    assert_eq!(
        testo_copia(prova.copia().env("TUMAS_LINGUA", "en")),
        "Copied: 1 file, 1 B\nAlready present: 3\nSkipped: 1\nErrors: 0\n"
    );
}

#[test]
fn copia_onedrive_stampa_il_cloud_e_gli_omonimi_in_inglese() {
    let prova = ProvaCopia::nuova("onedrive-avvisi-inglesi");
    let destinazione = prova.destinazione("Scrivania");
    fs::create_dir(&destinazione).unwrap();
    fs::write(destinazione.join("omonimo-a"), b"locale").unwrap();
    let cloud_a = file_sparso(&prova, "OneDrive/Scrivania/cloud-a");
    let omonimo_a = prova.scrivi("OneDrive/Scrivania/omonimo-a", b"a");

    for prova_a_secco in [true, false] {
        let mut comando = copia_onedrive(&prova);
        comando.env("TUMAS_LINGUA", "en");
        let esito = if prova_a_secco {
            comando.arg("--dry-run");
            "will not be copied"
        } else {
            "was not copied"
        };
        assert!(testo_copia(&mut comando).ends_with(&format!(
            "Warning: 1 OneDrive file is only in the cloud and {esito}:\n  {}\n\
             Open it in Windows or download it from the OneDrive website.\n\
             Warning: 1 OneDrive file has the same name as another file and {esito}:\n  {}\n",
            cloud_a.display(),
            omonimo_a.display()
        )));
    }

    fs::write(destinazione.join("omonimo-b"), b"locale").unwrap();
    let cloud_b = file_sparso(&prova, "OneDrive/Desktop/cloud-b");
    let omonimo_b = prova.scrivi("OneDrive/Desktop/omonimo-b", b"b");
    for prova_a_secco in [true, false] {
        let mut comando = copia_onedrive(&prova);
        comando.env("TUMAS_LINGUA", "en");
        let esito = if prova_a_secco {
            comando.arg("--dry-run");
            "will not be copied"
        } else {
            "were not copied"
        };
        assert!(testo_copia(&mut comando).ends_with(&format!(
            "Warning: 2 OneDrive files are only in the cloud and {esito}:\n  {}\n  {}\n\
             Open them in Windows or download them from the OneDrive website.\n\
             Warning: 2 OneDrive files have the same name as another file and {esito}:\n  {}\n  {}\n",
            cloud_b.display(),
            cloud_a.display(),
            omonimo_b.display(),
            omonimo_a.display()
        )));
    }
}

#[test]
fn copia_onedrive_unisce_le_cartelle_locali_e_quelle_di_onedrive() {
    let prova = ProvaCopia::nuova("onedrive-unione");
    let file = [
        ("Desktop", "Scrivania", "locale"),
        ("Documents", "Documenti", "locale"),
        ("OneDrive/Desktop", "Scrivania", "cloud"),
        ("OneDrive/Documenti", "Documenti", "cloud"),
        ("OneDrive/Immagini", "Immagini", "cloud"),
    ];
    for (sorgente, _, nome) in file {
        prova.scrivi(&format!("{sorgente}/{nome}"), b"abc");
    }
    assert_eq!(
        json_copia(&mut copia_onedrive(&prova)),
        conteggi_onedrive(conteggi(5, 0, 0, 15, false), &[], &[])
    );
    for (_, destinazione, nome) in file {
        assert_eq!(
            fs::read(prova.destinazione(destinazione).join(nome)).unwrap(),
            b"abc"
        );
    }
    assert!(!prova.home.join("OneDrive").exists());
    assert_eq!(
        testo_copia(&mut copia_onedrive(&prova)),
        "Copiati: 0 file, 0 B\nGià presenti: 5\nSaltati: 0\nErrori: 0\n"
    );
}

#[test]
fn copia_onedrive_rispetta_il_filtro() {
    let prova = ProvaCopia::nuova("onedrive-filtro");
    for nome in [
        "Documents/locale",
        "Desktop/locale",
        "Pictures/locale",
        "OneDrive/Documents/inglese",
        "OneDrive/Documenti/italiano",
        "OneDrive/Scrivania/cloud",
        "OneDrive/Pictures/cloud",
        "Music/locale",
        "Videos/locale",
        "Downloads/locale",
    ] {
        prova.scrivi(nome, b"x");
    }
    assert_eq!(
        json_copia(copia_onedrive(&prova).args(["--folders", "documents"])),
        conteggi_onedrive(conteggi(3, 0, 0, 3, false), &[], &[])
    );
    for nome in ["locale", "inglese", "italiano"] {
        assert!(prova.destinazione("Documenti").join(nome).is_file());
    }
    let mut altre = copia_onedrive(&prova);
    altre.args(["--folders", "music,videos,downloads"]);
    assert_eq!(
        testo_copia(&mut altre),
        "Copiati: 3 file, 3 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n"
    );
    assert_eq!(
        json_copia(&mut altre),
        conteggi_onedrive(conteggi(0, 3, 0, 0, false), &[], &[])
    );
    for nome in ["Musica", "Video", "Scaricati"] {
        assert!(prova.destinazione(nome).join("locale").is_file());
    }
    assert!(!prova.destinazione("Scrivania").exists());
    assert!(!prova.destinazione("Immagini").exists());
}

#[test]
fn copia_onedrive_prova_e_copia_concordano_e_gli_avvisi_sono_ordinati() {
    let prova = ProvaCopia::nuova("onedrive-prova");
    let cloud_scrivania = file_sparso(&prova, "OneDrive/Scrivania/solo");
    let cloud_documenti = file_sparso(&prova, "OneDrive/Documenti/solo");
    file_sparso(&prova, "OneDrive/Desktop/desktop.ini");
    prova.scrivi("Desktop/solo", b"x");
    prova.scrivi("Documents/solo", b"x");
    prova.scrivi("Desktop/file", b"x");
    fs::create_dir(prova.profilo.join("Desktop/Vuota")).unwrap();
    prova.scrivi("OneDrive/Desktop/Vuota", b"x");
    prova.scrivi("OneDrive/Desktop/file/sotto", b"x");
    prova.scrivi("OneDrive/Pictures/file", b"x");
    let omonimo_scrivania = prova.scrivi("OneDrive/Scrivania/file", b"xx");
    let omonimo_immagini = prova.scrivi("OneDrive/Immagini/file", b"xx");
    let avvisi = |esito: &str| {
        format!(
            "Attenzione: 2 file di OneDrive sono solo nel cloud e non {esito}:\n  {}\n  {}\n\
             Aprili in Windows oppure scaricali dal sito di OneDrive.\n\
             Attenzione: 2 file di OneDrive hanno lo stesso nome di un altro file e non {esito}:\n  {}\n  {}\n",
            cloud_documenti.display(),
            cloud_scrivania.display(),
            omonimo_immagini.display(),
            omonimo_scrivania.display()
        )
    };
    let avviso_atteso = avvisi("verranno copiati");
    assert_eq!(
        testo_copia(copia_onedrive(&prova).arg("--dry-run")),
        format!(
            "Prova: nessun file viene scritto.\nDa copiare: 4 file, 4 B\nGià presenti: 0\nSaltati: 3\nErrori: 0\n{avviso_atteso}"
        )
    );
    let mut simulazione = json_copia(copia_onedrive(&prova).arg("--dry-run"));
    assert_eq!(
        simulazione,
        conteggi_onedrive(
            conteggi(4, 0, 3, 4, true),
            &[&cloud_documenti, &cloud_scrivania],
            &[&omonimo_immagini, &omonimo_scrivania]
        )
    );
    assert_eq!(fs::read_dir(&prova.home).unwrap().count(), 0);
    assert!(!prova.temporanea.0.join("argomenti-df").exists());
    simulazione["prova"] = json!(false);
    assert_eq!(json_copia(&mut copia_onedrive(&prova)), simulazione);
    let avviso_atteso = avvisi("sono stati copiati");
    assert_eq!(
        testo_copia(&mut copia_onedrive(&prova)),
        format!("Copiati: 0 file, 0 B\nGià presenti: 4\nSaltati: 3\nErrori: 0\n{avviso_atteso}")
    );
}

#[test]
fn copia_onedrive_esclude_il_file_solo_nel_cloud_dallo_spazio_e_dai_conteggi() {
    let prova = ProvaCopia::nuova("onedrive-sparso");
    let sparso = file_sparso(&prova, "OneDrive/Desktop/sparso");
    prova.scrivi("OneDrive/Desktop/normale", b"abc");
    let avviso = |esito: &str| {
        format!(
            "Attenzione: 1 file di OneDrive è solo nel cloud e non {esito}:\n  {}\n\
             Aprilo in Windows oppure scaricalo dal sito di OneDrive.\n",
            sparso.display()
        )
    };
    let avviso_atteso = avviso("verrà copiato");
    assert_eq!(
        testo_copia(copia_onedrive(&prova).arg("--dry-run")),
        format!(
            "Prova: nessun file viene scritto.\nDa copiare: 1 file, 3 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n{avviso_atteso}"
        )
    );
    assert_eq!(
        json_copia(copia_onedrive(&prova).env("TUMAS_DF_DISPONIBILI", "3")),
        conteggi_onedrive(conteggi(1, 0, 0, 3, false), &[&sparso], &[])
    );
    let destinazione = prova.destinazione("Scrivania");
    assert!(!destinazione.join("sparso").exists());
    assert_eq!(fs::read(destinazione.join("normale")).unwrap(), b"abc");
    let avviso_atteso = avviso("è stato copiato");
    assert_eq!(
        testo_copia(&mut copia_onedrive(&prova)),
        format!("Copiati: 0 file, 0 B\nGià presenti: 1\nSaltati: 0\nErrori: 0\n{avviso_atteso}")
    );
}

#[test]
fn copia_onedrive_copia_file_piccoli_e_vuoti_e_ne_conserva_le_date() {
    let prova = ProvaCopia::nuova("onedrive-piccoli");
    let destinazione = prova.destinazione("Immagini");
    let file = [("piccolo", &b"abc"[..], 12345), ("vuoto", &b""[..], 67890)];
    for (nome, contenuto, secondi) in file {
        let sorgente = prova.scrivi(&format!("OneDrive/Pictures/{nome}"), contenuto);
        imposta_data(&sorgente, secondi);
    }
    assert_eq!(
        json_copia(&mut copia_onedrive(&prova)),
        conteggi_onedrive(conteggi(2, 0, 0, 3, false), &[], &[])
    );
    let controlla_destinazione = || {
        assert_eq!(fs::read_dir(&destinazione).unwrap().count(), 2);
        for (nome, contenuto, secondi) in file {
            let file = destinazione.join(nome);
            assert_eq!(fs::read(&file).unwrap(), contenuto);
            assert_eq!(
                fs::metadata(file).unwrap().modified().unwrap(),
                SystemTime::UNIX_EPOCH + Duration::from_secs(secondi)
            );
        }
    };
    controlla_destinazione();
    assert_eq!(
        testo_copia(&mut copia_onedrive(&prova)),
        "Copiati: 0 file, 0 B\nGià presenti: 2\nSaltati: 0\nErrori: 0\n"
    );
    controlla_destinazione();
}

#[test]
fn copia_onedrive_segnala_omonimi_nello_stesso_giro_anche_della_stessa_dimensione() {
    let prova = ProvaCopia::nuova("onedrive-omonimi-giro");
    prova.scrivi("Desktop/file", b"locale");
    let omonimo = prova.scrivi("OneDrive/Desktop/file", b"cloud");
    let avviso = |esito: &str| {
        format!(
            "Attenzione: 1 file di OneDrive ha lo stesso nome di un altro file e non {esito}:\n  {}\n",
            omonimo.display()
        )
    };
    let avviso_atteso = avviso("verrà copiato");
    assert_eq!(
        testo_copia(copia_onedrive(&prova).arg("--dry-run")),
        format!(
            "Prova: nessun file viene scritto.\nDa copiare: 1 file, 6 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n{avviso_atteso}"
        )
    );
    let avviso_atteso = avviso("è stato copiato");
    assert_eq!(
        testo_copia(&mut copia_onedrive(&prova)),
        format!("Copiati: 1 file, 6 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n{avviso_atteso}")
    );
    assert_eq!(
        fs::read(prova.destinazione("Scrivania").join("file")).unwrap(),
        b"locale"
    );

    prova.scrivi("OneDrive/Documents/file", b"abc");
    let omonimo_onedrive = prova.scrivi("OneDrive/Documenti/file", b"def");
    assert_eq!(
        json_copia(&mut copia_onedrive(&prova)),
        conteggi_onedrive(
            conteggi(1, 1, 0, 3, false),
            &[],
            &[&omonimo, &omonimo_onedrive]
        )
    );
    assert_eq!(
        fs::read(prova.destinazione("Documenti").join("file")).unwrap(),
        b"abc"
    );
}

#[test]
fn copia_onedrive_distingue_le_destinazioni_gia_presenti() {
    let prova = ProvaCopia::nuova("onedrive-omonimi-esistenti");
    let destinazione = prova.destinazione("Scrivania");
    fs::create_dir(&destinazione).unwrap();
    for nome in ["diverso", "uguale", "sparso"] {
        fs::write(destinazione.join(nome), b"xyz").unwrap();
    }
    let omonimo = prova.scrivi("OneDrive/Desktop/diverso", b"12345");
    prova.scrivi("OneDrive/Desktop/uguale", b"123");
    let sparso = file_sparso(&prova, "OneDrive/Desktop/sparso");

    assert_eq!(
        json_copia(&mut copia_onedrive(&prova)),
        conteggi_onedrive(conteggi(0, 1, 0, 0, false), &[&sparso], &[&omonimo])
    );
    for nome in ["diverso", "uguale", "sparso"] {
        assert_eq!(fs::read(destinazione.join(nome)).unwrap(), b"xyz");
    }
}

#[test]
fn copia_onedrive_ignora_la_radice_assente_o_collegata_e_aggiunge_le_chiavi_solo_con_opzione() {
    let prova = ProvaCopia::nuova("onedrive-radice");
    let esterna = prova.temporanea.0.join("Esterna");
    fs::create_dir_all(esterna.join("Desktop")).unwrap();
    fs::write(esterna.join("Desktop/esterno"), b"xyz").unwrap();
    assert_eq!(json_copia(&mut prova.copia()), conteggi(0, 0, 0, 0, false));
    let json = testo_copia(copia_onedrive(&prova).arg("--json"));
    assert!(json.ends_with(
        "  \"onedrive_non_copiate\": [],\n  \"onedrive_solo_cloud\": [],\n  \"onedrive_omonimi\": []\n}\n"
    ), "{json}");
    assert_eq!(
        serde_json::from_str::<Value>(&json).unwrap(),
        conteggi_onedrive(conteggi(0, 0, 0, 0, false), &[], &[])
    );

    symlink(esterna, prova.profilo.join("OneDrive")).unwrap();
    assert_eq!(testo_copia(copia_onedrive(&prova).arg("--json")), json);
    assert_eq!(
        testo_copia(&mut copia_onedrive(&prova)),
        "Copiati: 0 file, 0 B\nGià presenti: 0\nSaltati: 0\nErrori: 0\n"
    );
    assert_eq!(fs::read_dir(&prova.home).unwrap().count(), 0);
}
