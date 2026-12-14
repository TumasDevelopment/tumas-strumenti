#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{self, Command},
};

use serde_json::{Value, json};

const PROGRAMMI: [(&str, &str); 3] = [
    ("lspci", "TUMAS_LSPCI"),
    ("mokutil", "TUMAS_MOKUTIL"),
    ("systemd-detect-virt", "TUMAS_SYSTEMD_DETECT_VIRT"),
];

const SCRIPT: &str = r#"#!/bin/sh
{
    for argomento do
        printf '%s\n' "$argomento"
    done
} > "$0.argomenti"
cat "$0.stdout"
IFS= read -r codice < "$0.codice"
exit "$codice"
"#;

const USB: &str =
    "Class:\tUSB controller [0c03]\nVendor:\tIntel Corporation [8086]\nDevice:\tUSB [a0ed]";
const AVVISO_RAID: &str = "Controller dei dischi in modalità RAID: se Windows usa Intel RST o VMD l'installatore potrebbe non vedere il disco.";

struct Prova(PathBuf);

impl Prova {
    fn nuova(nome: &str) -> Self {
        let cartella = env::temp_dir().join(format!("tumas-hardware-{}-{nome}", process::id()));
        fs::create_dir(&cartella).unwrap();
        let prova = Self(cartella);
        fs::create_dir(prova.0.join("radice")).unwrap();
        for (programma, _) in PROGRAMMI {
            let percorso = prova.0.join(programma);
            fs::write(&percorso, SCRIPT).unwrap();
            fs::set_permissions(percorso, fs::Permissions::from_mode(0o700)).unwrap();
        }
        prova.risposta("lspci", "", 0);
        prova.risposta("mokutil", "SecureBoot enabled\n", 0);
        prova.risposta("systemd-detect-virt", "none\n", 1);
        prova
    }

    fn scrivi(&self, percorso: &str, contenuto: &str) {
        let file = self.0.join("radice").join(percorso);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contenuto).unwrap();
    }

    fn dati_tipici(&self) {
        self.scrivi(
            "etc/os-release",
            "PRETTY_NAME = \"Tumas OS 0.5.0\"\nIMAGE_VERSION='0.5.0.20261210'\nVERSION_ID=45\n",
        );
        self.scrivi("proc/sys/kernel/osrelease", "6.17.8-300.fc43.x86_64\n");
        let mut cpuinfo = "model name\t: Intel(R) Core(TM) i5-1235U\n".to_owned();
        for numero in 0..8 {
            cpuinfo.push_str(&format!("processor\t: {numero}\n"));
        }
        self.scrivi("proc/cpuinfo", &cpuinfo);
        self.scrivi("proc/meminfo", "MemTotal: 16285832 kB\nMemFree: 42 kB\n");
    }

    fn avvio_uefi_con_tpm(&self) {
        for percorso in ["sys/firmware/efi", "sys/class/tpm/tpm0"] {
            fs::create_dir_all(self.0.join("radice").join(percorso)).unwrap();
        }
    }

    fn risposta(&self, programma: &str, stdout: &str, codice: u8) {
        fs::write(self.0.join(format!("{programma}.stdout")), stdout).unwrap();
        fs::write(
            self.0.join(format!("{programma}.codice")),
            format!("{codice}\n"),
        )
        .unwrap();
    }

    fn rimuovi_programma(&self, programma: &str) {
        fs::remove_file(self.0.join(programma)).unwrap();
    }

    fn esegui(&self, argomenti: &[&str]) -> (String, String) {
        self.esegui_in("it", argomenti)
    }

    fn esegui_in(&self, lingua: &str, argomenti: &[&str]) -> (String, String) {
        let mut comando = Command::new(env!("CARGO_BIN_EXE_tumas"));
        comando
            .arg("hardware")
            .args(argomenti)
            .env("TUMAS_LINGUA", lingua)
            .env("TUMAS_RADICE", self.0.join("radice"));
        for (programma, variabile) in PROGRAMMI {
            comando.env(variabile, self.0.join(programma));
        }
        let output = comando.output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        (
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    }

    fn json(&self) -> (Value, String) {
        let (stdout, stderr) = self.esegui(&["--json"]);
        (serde_json::from_str(&stdout).unwrap(), stderr)
    }
}

impl Drop for Prova {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn prova_pc_reale(nome: &str) -> Prova {
    let prova = Prova::nuova(nome);
    prova.dati_tipici();
    prova.risposta("mokutil", "SecureBoot disabled\n", 0);
    prova.risposta(
        "lspci",
        &[
            "Slot:\t01:00.0\nClass:\tVGA compatible controller [0300]\nVendor:\tNVIDIA Corporation [10de]\nDevice:\tGA106 [GeForce RTX 3060] [2504]\nSVendor:\tEsempio [1043]\nSDevice:\tDevice [8810]\nDriver:\tnouveau",
            "Class:\tNetwork controller [0280]\nVendor:\tIntel Corporation [8086]\nDevice:\tWi-Fi 6 AX201 [a0f0]\nModule:\tiwlwifi",
            "Class:\tAudio device [0403]\nVendor:\tIntel Corporation [8086]\nDevice:\tAudio [a0c8]\nDriver:\tsnd_hda_intel",
            "Class:\tSATA controller [0106]\nVendor:\tIntel Corporation [8086]\nDevice:\tSATA [a0d3]\nDriver:\tahci",
            USB,
            "Class:\tEthernet controller [0200]\nVendor:\tIntel Corporation [8086]\nDevice:\tEthernet [15f3]\nDriver:\tigc",
        ]
        .join("\n\n"),
        0,
    );
    prova
}

#[test]
fn mostra_il_riepilogo_di_un_pc_reale() {
    let prova = prova_pc_reale("pc-reale");
    let (testo, errori) = prova.esegui(&[]);
    assert_eq!(
        testo,
        "Sistema: Tumas OS 0.5.0
Versione: 0.5.0.20261210
Kernel: 6.17.8-300.fc43.x86_64
Processore: Intel(R) Core(TM) i5-1235U
Processori logici: 8
RAM: 15,5 GiB
Avvio: BIOS
Secure Boot: spento
TPM: assente
Macchina virtuale: none
Dispositivi:
  Scheda grafica  NVIDIA Corporation GA106 [GeForce RTX 3060] [10de:2504]  driver: nouveau
  Wi-Fi  Intel Corporation Wi-Fi 6 AX201 [8086:a0f0]  driver: nessuno
  Audio  Intel Corporation Audio [8086:a0c8]  driver: snd_hda_intel
  Disco  Intel Corporation SATA [8086:a0d3]  driver: ahci
  Rete cablata  Intel Corporation Ethernet [8086:15f3]  driver: igc
Avvisi:
  - Wi-Fi senza driver: Intel Corporation Wi-Fi 6 AX201 [8086:a0f0].
  - Scheda NVIDIA con driver nouveau: funziona con il driver libero, la variante NVIDIA non è ancora disponibile.
  - Secure Boot è spento.
  - L'avvio non è UEFI.
"
    );
    assert!(!testo.contains("USB"));
    assert!(errori.is_empty(), "{errori}");
    for (programma, argomenti) in [
        ("lspci", "-vmmnnk\n"),
        ("mokutil", "--sb-state\n"),
        ("systemd-detect-virt", ""),
    ] {
        assert_eq!(
            fs::read_to_string(prova.0.join(format!("{programma}.argomenti"))).unwrap(),
            argomenti
        );
    }
}

#[test]
fn mostra_uefi_tpm_e_avviso_raid() {
    let prova = Prova::nuova("uefi");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    prova.risposta(
        "lspci",
        "Class:\tNon-Volatile memory controller [0108]\nVendor:\tSamsung [144d]\nDevice:\tNVMe [a80a]\nDriver:\tnvme\n\nClass:\tRAID bus controller [0104]\nVendor:\tIntel Corporation [8086]\nDevice:\tVMD [467f]\nDriver:\tvmd",
        0,
    );
    let (testo, errori) = prova.esegui(&[]);
    assert!(testo.contains("Avvio: UEFI\nSecure Boot: attivo\nTPM: presente\n"));
    assert!(testo.contains("  Disco  Samsung NVMe [144d:a80a]  driver: nvme\n"));
    assert!(testo.contains("  Disco  Intel Corporation VMD [8086:467f]  driver: vmd\n"));
    assert_eq!(
        testo.split_once("Avvisi:\n").unwrap().1,
        format!("  - {AVVISO_RAID}\n")
    );
    assert!(errori.is_empty(), "{errori}");
    assert_eq!(prova.json().0["avvisi"], json!([AVVISO_RAID]));
}

#[test]
fn mostra_dischi_scsi_e_virtio_senza_avvisi() {
    let prova = Prova::nuova("scsi-virtio");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    prova.risposta("systemd-detect-virt", "kvm\n", 0);
    prova.risposta(
        "lspci",
        &[
            "Class:\tSCSI storage controller [0100]\nVendor:\tLSI Logic [1000]\nDevice:\tSCSI [0012]\nDriver:\tmptspi",
            "Class:\tVirtio block device [0100]\nVendor:\tRed Hat [1af4]\nDevice:\tVirtio block [1001]\nDriver:\tvirtio-pci",
            "Class:\tVirtio block device [0100]\nVendor:\tRed Hat [1af4]\nDevice:\tVirtio block [1042]",
        ]
        .join("\n\n"),
        0,
    );

    let (testo, errori) = prova.esegui(&[]);
    let (dati, errori_json) = prova.json();
    let dispositivi = dati["dispositivi"].as_array().unwrap();
    let attesi = [
        ("LSI Logic SCSI", "1000:0012", "mptspi"),
        ("Red Hat Virtio block", "1af4:1001", "virtio-pci"),
        ("Red Hat Virtio block", "1af4:1042", "nessuno"),
    ];
    assert_eq!(dispositivi.len(), attesi.len());
    for (nome, pci, driver) in attesi {
        assert!(testo.contains(&format!("  Disco  {nome} [{pci}]  driver: {driver}\n")));
        assert!(dispositivi.contains(&json!({
            "tipo": "Disco", "nome": nome, "pci": pci, "driver": driver
        })));
    }
    assert!(!testo.contains("Avvisi:"), "{testo}");
    assert_eq!(dati["avvisi"], json!([]));
    assert!(errori.is_empty(), "{errori}");
    assert!(errori_json.is_empty(), "{errori_json}");
}

#[test]
fn riporta_lo_stato_di_secure_boot() {
    let prova = Prova::nuova("secure-boot");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    let (testo, errori) = prova.esegui(&[]);
    assert!(testo.contains("Secure Boot: attivo\n"));
    assert!(!testo.contains("Avvisi:"));
    assert!(errori.is_empty(), "{errori}");

    prova.risposta("mokutil", "SecureBoot disabled\n", 0);
    let (testo, errori) = prova.esegui(&[]);
    assert!(testo.contains("Secure Boot: spento\n"));
    assert!(testo.ends_with("Avvisi:\n  - Secure Boot è spento.\n"));
    assert!(errori.is_empty(), "{errori}");

    prova.rimuovi_programma("mokutil");
    let (testo, errori) = prova.esegui(&[]);
    assert!(testo.contains("Secure Boot: sconosciuto\n"));
    assert!(!testo.contains("Avvisi:"));
    assert!(
        errori.starts_with("Avviso: mokutil non è disponibile: "),
        "{errori}"
    );
    assert_eq!(prova.json().0["secure_boot"], "sconosciuto");
}

#[test]
fn segnala_lspci_assente_o_fallito() {
    let prova = Prova::nuova("lspci-fallito");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    prova.risposta("lspci", USB, 2);
    for atteso in [
        "Avviso: impossibile leggere i dispositivi: lspci è uscito con codice 2.",
        "Avviso: impossibile leggere i dispositivi: lspci non è disponibile:",
    ] {
        let (testo, errori) = prova.esegui(&[]);
        assert!(testo.contains("Dispositivi: sconosciuto\n"));
        assert!(errori.starts_with(atteso), "{errori}");
        let (dati, errori_json) = prova.json();
        assert_eq!(dati.get("dispositivi"), Some(&Value::Null));
        assert_eq!(errori_json, errori);
        if atteso.ends_with("2.") {
            prova.rimuovi_programma("lspci");
        }
    }
}

#[test]
fn distingue_kvm_da_un_pc_reale() {
    let prova = Prova::nuova("virtuale");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    for (risposta, codice, valore_testo) in [
        ("kvm", 0, "kvm"),
        ("vmware", 0, "vmware"),
        ("microsoft", 0, "microsoft"),
        ("oracle", 0, "oracle"),
        ("apple", 0, "apple"),
        ("none", 0, "none"),
        ("none", 1, "none"),
        ("QEMU", 0, "QEMU"),
        ("qemu-altro", 0, "qemu-altro"),
    ] {
        prova.risposta("systemd-detect-virt", risposta, codice);
        let (testo, errori) = prova.esegui(&[]);
        assert!(testo.contains(&format!("Macchina virtuale: {valore_testo}\n")));
        assert!(!testo.contains("Avvisi:"));
        assert!(errori.is_empty(), "{errori}");
        let (dati, errori) = prova.json();
        assert_eq!(dati["virtuale"], risposta);
        assert_eq!(dati["avvisi"], json!([]), "{risposta}");
        assert!(errori.is_empty(), "{errori}");
    }
}

#[test]
fn avvisa_solo_l_emulazione_senza_accelerazione() {
    const TESTO_AVVISO: &str = "Macchina virtuale emulata senza accelerazione hardware: il sistema è lento. Attiva l'accelerazione (KVM, WHPX o Hypervisor.framework) o, se il processore è diverso, usa una scheda video virtio con OpenGL (VirGL).";
    let prova = Prova::nuova("emulazione");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    prova.risposta("systemd-detect-virt", "qemu\n", 0);

    let (testo, errori) = prova.esegui(&[]);
    assert!(testo.contains("Macchina virtuale: qemu\n"));
    assert_eq!(testo.matches(TESTO_AVVISO).count(), 1);
    assert!(testo.ends_with(&format!("Avvisi:\n  - {TESTO_AVVISO}\n")));
    assert!(errori.is_empty(), "{errori}");
    let (dati, errori) = prova.json();
    assert_eq!(dati["virtuale"], "qemu");
    assert_eq!(dati["avvisi"], json!([TESTO_AVVISO]));
    assert!(errori.is_empty(), "{errori}");

    prova.risposta("mokutil", "SecureBoot disabled\n", 0);
    let (testo, errori) = prova.esegui(&[]);
    assert!(testo.ends_with(&format!(
        "Avvisi:\n  - Secure Boot è spento.\n  - {TESTO_AVVISO}\n"
    )));
    assert!(errori.is_empty(), "{errori}");
    let (dati, errori) = prova.json();
    assert_eq!(
        dati["avvisi"],
        json!(["Secure Boot è spento.", TESTO_AVVISO])
    );
    assert!(errori.is_empty(), "{errori}");
}

#[test]
fn non_avvisa_se_il_rilevatore_della_macchina_virtuale_fallisce() {
    let prova = Prova::nuova("rilevatore-virtuale");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    prova.risposta("systemd-detect-virt", "", 2);

    for atteso in [
        "Avviso: impossibile rilevare la macchina virtuale: systemd-detect-virt è uscito con codice 2.",
        "Avviso: systemd-detect-virt non è disponibile:",
    ] {
        let (testo, errori) = prova.esegui(&[]);
        assert!(testo.contains("Macchina virtuale: sconosciuto\n"));
        assert!(!testo.contains("Avvisi:"));
        assert!(errori.starts_with(atteso), "{errori}");
        let (dati, errori_json) = prova.json();
        assert_eq!(dati.get("virtuale"), Some(&Value::Null));
        assert_eq!(dati["avvisi"], json!([]));
        assert_eq!(errori_json, errori);
        if atteso.ends_with("2.") {
            prova.rimuovi_programma("systemd-detect-virt");
        }
    }
}

#[test]
fn espone_le_chiavi_e_i_tipi_json() {
    let prova = Prova::nuova("json");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    prova.scrivi(
        "etc/os-release",
        "PRETTY_NAME=Tumas OS 0.5.0\nIMAGE_VERSION=\"\"\nVERSION_ID='45'\n",
    );
    prova.risposta(
        "lspci",
        "Class:\tVGA compatible controller [0300]\nVendor:\tNVIDIA Corporation [10de]\nDevice:\tGA106 [GeForce RTX 3060] [2504]\nDriver:\tnouveau",
        0,
    );
    let (dati, errori) = prova.json();
    assert_eq!(
        dati,
        json!({
            "sistema": "Tumas OS 0.5.0",
            "versione": "45",
            "kernel": "6.17.8-300.fc43.x86_64",
            "processore": "Intel(R) Core(TM) i5-1235U",
            "processori_logici": 8,
            "ram_byte": 16_676_691_968u64,
            "uefi": true,
            "secure_boot": "attivo",
            "tpm": true,
            "virtuale": "none",
            "dispositivi": [{
                "tipo": "Scheda grafica",
                "nome": "NVIDIA Corporation GA106 [GeForce RTX 3060]",
                "pci": "10de:2504",
                "driver": "nouveau"
            }],
            "avvisi": [
                "Scheda NVIDIA con driver nouveau: funziona con il driver libero, la variante NVIDIA non è ancora disponibile."
            ]
        })
    );
    assert!(errori.is_empty(), "{errori}");
}

#[test]
fn non_espone_hostname_mac_o_radice() {
    let prova = Prova::nuova("privacy");
    prova.scrivi("etc/hostname", "pc-di-mario\n");
    prova.scrivi("sys/class/net/eth0/address", "aa:bb:cc:dd:ee:ff\n");
    for argomenti in [&[][..], &["--json"][..]] {
        let (testo, errori) = prova.esegui(argomenti);
        assert!(!errori.is_empty());
        for privato in [
            "pc-di-mario",
            "aa:bb:cc:dd:ee:ff",
            prova.0.to_str().unwrap(),
        ] {
            assert!(!testo.contains(privato), "{testo}");
            assert!(!errori.contains(privato), "{errori}");
        }
    }
}

#[test]
fn indica_i_dati_mancanti_e_riporta_gli_errori_in_ordine() {
    let prova = Prova::nuova("dati-mancanti");
    prova.rimuovi_programma("lspci");
    prova.risposta("mokutil", "Risposta inattesa\n", 0);
    prova.risposta("systemd-detect-virt", "", 2);
    let (testo, errori) = prova.esegui(&[]);
    assert!(testo.starts_with(
        "Sistema: sconosciuto\nVersione: sconosciuta\nKernel: sconosciuto\nProcessore: sconosciuto\nProcessori logici: sconosciuti\nRAM: sconosciuta\n"
    ));
    assert!(testo.contains("Macchina virtuale: sconosciuto\n"));
    let prefissi = [
        "Avviso: impossibile leggere /etc/os-release:",
        "Avviso: impossibile leggere il kernel:",
        "Avviso: impossibile leggere il processore:",
        "Avviso: impossibile leggere la RAM:",
        "Avviso: impossibile leggere i dispositivi: lspci non è disponibile:",
        "Avviso: risposta di mokutil non riconosciuta: «Risposta inattesa».",
        "Avviso: impossibile rilevare la macchina virtuale: systemd-detect-virt è uscito con codice 2.",
    ];
    assert_eq!(errori.lines().count(), prefissi.len(), "{errori}");
    for (riga, prefisso) in errori.lines().zip(prefissi) {
        assert!(riga.starts_with(prefisso), "{riga}");
    }
    let (dati, errori_json) = prova.json();
    assert_eq!(errori_json, errori);
    for chiave in [
        "sistema",
        "versione",
        "kernel",
        "processore",
        "processori_logici",
        "ram_byte",
        "virtuale",
        "dispositivi",
    ] {
        assert_eq!(dati.get(chiave), Some(&Value::Null), "{chiave}");
    }
    assert_eq!(dati["secure_boot"], "sconosciuto");
}

#[test]
fn ignora_bridge_e_controller_usb() {
    let prova = Prova::nuova("nessun-dispositivo");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    prova.risposta(
        "lspci",
        &format!("Class:\tPCI bridge [0604]\r\n \r\n{USB}\n"),
        0,
    );
    let (testo, errori) = prova.esegui(&[]);
    assert!(testo.ends_with("Dispositivi: nessuno\n"));
    assert!(errori.is_empty(), "{errori}");
    assert_eq!(prova.json().0["dispositivi"], json!([]));
}

#[test]
fn mostra_il_riepilogo_di_un_pc_reale_in_inglese() {
    let prova = prova_pc_reale("pc-reale-en");
    let (testo, errori) = prova.esegui_in("en", &[]);
    assert_eq!(
        testo,
        "System: Tumas OS 0.5.0
Version: 0.5.0.20261210
Kernel: 6.17.8-300.fc43.x86_64
Processor: Intel(R) Core(TM) i5-1235U
Logical processors: 8
RAM: 15,5 GiB
Boot: BIOS
Secure Boot: disabled
TPM: absent
Virtual machine: none
Devices:
  Graphics card  NVIDIA Corporation GA106 [GeForce RTX 3060] [10de:2504]  driver: nouveau
  Wi-Fi  Intel Corporation Wi-Fi 6 AX201 [8086:a0f0]  driver: none
  Audio  Intel Corporation Audio [8086:a0c8]  driver: snd_hda_intel
  Disk  Intel Corporation SATA [8086:a0d3]  driver: ahci
  Wired network  Intel Corporation Ethernet [8086:15f3]  driver: igc
Warnings:
  - Wi-Fi without a driver: Intel Corporation Wi-Fi 6 AX201 [8086:a0f0].
  - NVIDIA card with the nouveau driver: it works with the free driver, the NVIDIA variant is not available yet.
  - Secure Boot is disabled.
  - The boot is not UEFI.
"
    );
    assert!(errori.is_empty(), "{errori}");
}

#[test]
fn localizza_gli_avvisi_raid_e_qemu_e_preserva_la_struttura_json() {
    let prova = Prova::nuova("json-en");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    prova.risposta("systemd-detect-virt", "qemu\n", 0);
    prova.risposta(
        "lspci",
        "Class:\tVGA compatible controller [0300]\n\nClass:\tRAID bus controller [0104]\nVendor:\tIntel Corporation [8086]\nDevice:\tVMD [467f]\nDriver:\tvmd",
        0,
    );

    let avvisi = [
        "Graphics card without a driver: unknown [unknown].",
        "Disk controller in RAID mode: if Windows uses Intel RST or VMD the installer may not see the disk.",
        "Virtual machine emulated without hardware acceleration: the system is slow. Enable acceleration (KVM, WHPX or Hypervisor.framework) or, if the processor is different, use a virtio video card with OpenGL (VirGL).",
    ];
    let (testo, errori) = prova.esegui_in("en", &[]);
    assert!(testo.contains("Boot: UEFI\nSecure Boot: enabled\nTPM: present\n"));
    assert!(testo.contains("Virtual machine: qemu\n"));
    assert!(testo.contains("  Graphics card  unknown [unknown]  driver: none\n"));
    assert_eq!(
        testo.split_once("Warnings:\n").unwrap().1,
        format!("  - {}\n", avvisi.join("\n  - "))
    );
    assert!(errori.is_empty(), "{errori}");

    let (testo, errori) = prova.esegui_in("en", &["--json"]);
    assert_eq!(
        serde_json::from_str::<Value>(&testo).unwrap(),
        json!({
            "sistema": "Tumas OS 0.5.0",
            "versione": "0.5.0.20261210",
            "kernel": "6.17.8-300.fc43.x86_64",
            "processore": "Intel(R) Core(TM) i5-1235U",
            "processori_logici": 8,
            "ram_byte": 16_676_691_968u64,
            "uefi": true,
            "secure_boot": "attivo",
            "tpm": true,
            "virtuale": "qemu",
            "dispositivi": [
                {"tipo": "Scheda grafica", "nome": "sconosciuto", "pci": "sconosciuto", "driver": "nessuno"},
                {"tipo": "Disco", "nome": "Intel Corporation VMD", "pci": "8086:467f", "driver": "vmd"}
            ],
            "avvisi": avvisi
        })
    );
    assert!(errori.is_empty(), "{errori}");
}

#[test]
fn indica_i_dati_mancanti_e_gli_errori_in_inglese() {
    let prova = Prova::nuova("dati-mancanti-en");
    prova.rimuovi_programma("lspci");
    prova.risposta("mokutil", "Unexpected response\n", 0);
    prova.risposta("systemd-detect-virt", "", 2);

    let (testo, errori) = prova.esegui_in("en", &[]);
    assert_eq!(
        testo,
        "System: unknown
Version: unknown
Kernel: unknown
Processor: unknown
Logical processors: unknown
RAM: unknown
Boot: BIOS
Secure Boot: unknown
TPM: absent
Virtual machine: unknown
Devices: unknown
Warnings:
  - The boot is not UEFI.
"
    );
    let prefissi = [
        "Warning: cannot read /etc/os-release:",
        "Warning: cannot read the kernel:",
        "Warning: cannot read the processor:",
        "Warning: cannot read RAM:",
        "Warning: cannot read the devices: lspci is not available:",
        "Warning: unrecognized mokutil response: \"Unexpected response\".",
        "Warning: cannot detect the virtual machine: systemd-detect-virt exited with code 2.",
    ];
    assert_eq!(errori.lines().count(), prefissi.len(), "{errori}");
    for (riga, prefisso) in errori.lines().zip(prefissi) {
        assert!(riga.starts_with(prefisso), "{riga}");
    }
    let (_, errori_json) = prova.esegui_in("en", &["--json"]);
    assert_eq!(errori_json, errori);

    for (meminfo, atteso) in [
        ("MemFree: 42 kB\n", "MemTotal entry is missing"),
        ("MemTotal: abc kB\n", "invalid MemTotal value: \"abc\"."),
    ] {
        prova.scrivi("proc/meminfo", meminfo);
        let (_, errori) = prova.esegui_in("en", &[]);
        assert_eq!(
            errori.lines().nth(3).unwrap(),
            format!("Warning: cannot read RAM: {atteso}")
        );
    }
}

#[test]
fn segnala_in_inglese_gli_altri_errori_dei_programmi_di_rilevamento() {
    let prova = Prova::nuova("programmi-en");
    prova.dati_tipici();
    prova.avvio_uefi_con_tpm();
    let (testo, errori) = prova.esegui_in("en", &[]);
    assert!(testo.ends_with("Devices: none\n"));
    assert!(errori.is_empty(), "{errori}");

    prova.rimuovi_programma("systemd-detect-virt");
    prova.risposta("lspci", "", 2);
    prova.risposta("mokutil", "", 3);
    let (_, errori) = prova.esegui_in("en", &[]);
    let righe: Vec<_> = errori.lines().collect();
    assert_eq!(righe.len(), 3, "{errori}");
    assert_eq!(
        righe[0],
        "Warning: cannot read the devices: lspci exited with code 2."
    );
    assert_eq!(
        righe[1],
        "Warning: cannot read Secure Boot: mokutil exited with code 3."
    );
    assert!(righe[2].starts_with("Warning: systemd-detect-virt is not available:"));

    prova.rimuovi_programma("mokutil");
    let (_, errori) = prova.esegui_in("en", &[]);
    assert!(
        errori
            .lines()
            .any(|riga| riga.starts_with("Warning: mokutil is not available:")),
        "{errori}"
    );
}
