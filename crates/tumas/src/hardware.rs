use std::{
    fs,
    process::{ExitCode, Stdio},
};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::{
    compat::{comando_sostituibile, descrivi_uscita, dimensione_leggibile, leggi_ram, percorso},
    lingua::{Lingua, lingua, testo, testo_statico},
    togli_virgolette,
};

#[derive(Serialize)]
struct Riepilogo {
    sistema: Option<String>,
    versione: Option<String>,
    kernel: Option<String>,
    processore: Option<String>,
    processori_logici: Option<u64>,
    ram_byte: Option<u64>,
    uefi: bool,
    secure_boot: &'static str,
    tpm: bool,
    virtuale: Option<String>,
    dispositivi: Option<Vec<Dispositivo>>,
    avvisi: Vec<String>,
}

#[derive(Serialize)]
struct Dispositivo {
    tipo: &'static str,
    nome: String,
    pci: String,
    driver: String,
    #[serde(skip)]
    classe: String,
}

impl Dispositivo {
    fn tipo_testo(&self) -> &'static str {
        match self.tipo {
            "Scheda grafica" => testo_statico!("Scheda grafica", "Graphics card"),
            "Rete cablata" => testo_statico!("Rete cablata", "Wired network"),
            "Disco" => testo_statico!("Disco", "Disk"),
            tipo => tipo,
        }
    }
}

fn dato_dispositivo_testo(valore: &str) -> &str {
    match valore {
        "sconosciuto" => testo_statico!("sconosciuto", "unknown"),
        valore => valore,
    }
}

pub(crate) fn mostra(json: bool) -> Result<ExitCode> {
    let mut errori = Vec::new();
    let (sistema, versione) = dato(leggi_sistema(), &mut errori).unwrap_or_default();
    let kernel = dato(
        fs::read_to_string(percorso("/proc/sys/kernel/osrelease")).map_err(|errore| {
            testo!(
                "impossibile leggere il kernel: {errore}",
                "cannot read the kernel: {errore}",
                errore = errore
            )
        }),
        &mut errori,
    )
    .and_then(|testo| stringa_non_vuota(testo.trim()));
    let (processore, processori_logici) = dato(leggi_processore(), &mut errori)
        .map_or((None, None), |(modello, numero)| (modello, Some(numero)));
    let ram_byte = dato(leggi_ram().map_err(errore_ram_testo), &mut errori);
    let uefi = percorso("/sys/firmware/efi").exists();
    let tpm = percorso("/sys/class/tpm/tpm0").exists();
    let dispositivi = dato(leggi_dispositivi(), &mut errori);
    let secure_boot = dato(leggi_secure_boot(), &mut errori).unwrap_or("sconosciuto");
    let virtuale = dato(leggi_macchina_virtuale(), &mut errori);
    let avvisi = raccogli_avvisi(
        dispositivi.as_deref().unwrap_or_default(),
        secure_boot,
        uefi,
        virtuale.as_deref(),
    );
    let riepilogo = Riepilogo {
        sistema,
        versione,
        kernel,
        processore,
        processori_logici,
        ram_byte,
        uefi,
        secure_boot,
        tpm,
        virtuale,
        dispositivi,
        avvisi,
    };

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&riepilogo).context(testo_statico!(
                "Impossibile generare il riepilogo JSON",
                "Cannot generate the JSON summary"
            ))?
        );
    } else {
        riepilogo.stampa();
    }
    for errore in errori {
        let prefisso = testo_statico!("Avviso", "Warning");
        eprintln!("{prefisso}: {errore}");
    }
    Ok(ExitCode::SUCCESS)
}

fn dato<T>(esito: Result<T, String>, errori: &mut Vec<String>) -> Option<T> {
    match esito {
        Ok(valore) => Some(valore),
        Err(errore) => {
            errori.push(errore);
            None
        }
    }
}

fn errore_ram_testo(errore: String) -> String {
    if lingua() == Lingua::Italiano {
        return errore;
    }

    // Il lettore condiviso espone solo i messaggi italiani a questo modulo.
    let Some(dettaglio) = errore.strip_prefix("impossibile leggere la RAM: ") else {
        return errore;
    };
    if dettaglio == "voce MemTotal assente" {
        return "cannot read RAM: MemTotal entry is missing".into();
    }
    if let Some(valore) = dettaglio
        .strip_prefix("valore di MemTotal non valido: «")
        .and_then(|valore| valore.strip_suffix("»."))
    {
        return format!("cannot read RAM: invalid MemTotal value: \"{valore}\".");
    }
    format!("cannot read RAM: {dettaglio}")
}

fn stringa_non_vuota(valore: &str) -> Option<String> {
    (!valore.is_empty()).then(|| valore.to_owned())
}

fn leggi_sistema() -> Result<(Option<String>, Option<String>), String> {
    let testo = fs::read_to_string(percorso("/etc/os-release")).map_err(|errore| {
        testo!(
            "impossibile leggere /etc/os-release: {errore}",
            "cannot read /etc/os-release: {errore}",
            errore = errore
        )
    })?;
    let (mut sistema, mut image_version, mut version_id) = (None, None, None);
    for (chiave, valore) in testo.lines().filter_map(|riga| riga.split_once('=')) {
        let campo = match chiave.trim() {
            "PRETTY_NAME" => &mut sistema,
            "IMAGE_VERSION" => &mut image_version,
            "VERSION_ID" => &mut version_id,
            _ => continue,
        };
        *campo = stringa_non_vuota(togli_virgolette(valore.trim()));
    }
    Ok((sistema, image_version.or(version_id)))
}

fn leggi_processore() -> Result<(Option<String>, u64), String> {
    let testo = fs::read_to_string(percorso("/proc/cpuinfo")).map_err(|errore| {
        testo!(
            "impossibile leggere il processore: {errore}",
            "cannot read the processor: {errore}",
            errore = errore
        )
    })?;
    let mut modello = None;
    let mut numero = 0;
    for (chiave, valore) in testo.lines().filter_map(|riga| riga.split_once(':')) {
        match chiave.trim() {
            "model name" if modello.is_none() => modello = Some(valore.trim()),
            "processor" => numero += 1,
            _ => {}
        }
    }
    Ok((modello.and_then(stringa_non_vuota), numero))
}

fn leggi_secure_boot() -> Result<&'static str, String> {
    let output = comando_sostituibile("TUMAS_MOKUTIL", "mokutil")
        .arg("--sb-state")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| {
            testo!(
                "mokutil non è disponibile: {errore}",
                "mokutil is not available: {errore}",
                errore = errore
            )
        })?;
    let testo = String::from_utf8_lossy(&output.stdout);
    if testo.contains("SecureBoot enabled") {
        Ok("attivo")
    } else if testo.contains("SecureBoot disabled") {
        Ok("spento")
    } else if !output.status.success() {
        Err(testo!(
            "impossibile leggere Secure Boot: {uscita}",
            "cannot read Secure Boot: {uscita}",
            uscita = descrivi_uscita(output.status, "mokutil")
        ))
    } else {
        Err(testo!(
            "risposta di mokutil non riconosciuta: «{risposta}».",
            "unrecognized mokutil response: \"{risposta}\".",
            risposta = testo.trim()
        ))
    }
}

fn leggi_macchina_virtuale() -> Result<String, String> {
    let output = comando_sostituibile("TUMAS_SYSTEMD_DETECT_VIRT", "systemd-detect-virt")
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| {
            testo!(
                "systemd-detect-virt non è disponibile: {errore}",
                "systemd-detect-virt is not available: {errore}",
                errore = errore
            )
        })?;
    let testo = String::from_utf8_lossy(&output.stdout);
    let testo = testo.trim();
    if testo == "none" || (output.status.success() && !testo.is_empty()) {
        Ok(testo.to_owned())
    } else {
        Err(testo!(
            "impossibile rilevare la macchina virtuale: {uscita}",
            "cannot detect the virtual machine: {uscita}",
            uscita = descrivi_uscita(output.status, "systemd-detect-virt")
        ))
    }
}

fn leggi_dispositivi() -> Result<Vec<Dispositivo>, String> {
    let output = comando_sostituibile("TUMAS_LSPCI", "lspci")
        .arg("-vmmnnk")
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| {
            testo!(
                "impossibile leggere i dispositivi: lspci non è disponibile: {errore}",
                "cannot read the devices: lspci is not available: {errore}",
                errore = errore
            )
        })?;
    if !output.status.success() {
        return Err(testo!(
            "impossibile leggere i dispositivi: {uscita}",
            "cannot read the devices: {uscita}",
            uscita = descrivi_uscita(output.status, "lspci")
        ));
    }
    Ok(analizza_dispositivi(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

fn analizza_dispositivi(testo: &str) -> Vec<Dispositivo> {
    let mut dispositivi = Vec::new();
    let mut record = RecordPci::default();
    for riga in testo.lines().chain(std::iter::once("")) {
        if riga.trim().is_empty() {
            dispositivi.extend(std::mem::take(&mut record).dispositivo());
        } else if let Some((chiave, valore)) = riga.split_once(":\t") {
            match chiave {
                "Class" => record.classe = valore.trim(),
                "Vendor" => record.venditore = valore.trim(),
                "Device" => record.dispositivo = valore.trim(),
                "Driver" => record.driver = valore.trim(),
                _ => {}
            }
        }
    }
    dispositivi
}

#[derive(Default)]
struct RecordPci<'a> {
    classe: &'a str,
    venditore: &'a str,
    dispositivo: &'a str,
    driver: &'a str,
}

impl RecordPci<'_> {
    fn dispositivo(self) -> Option<Dispositivo> {
        let (_, classe) = separa_id(self.classe);
        let classe = classe?;
        let tipo = match classe {
            "0300" | "0302" | "0380" => "Scheda grafica",
            "0200" => "Rete cablata",
            "0280" => "Wi-Fi",
            "0401" | "0403" => "Audio",
            "0100" | "0104" | "0106" | "0108" => "Disco",
            _ => return None,
        };
        let (venditore, id_venditore) = separa_id(self.venditore);
        let (dispositivo, id_dispositivo) = separa_id(self.dispositivo);
        let nome = format!("{venditore} {dispositivo}");
        let pci = id_venditore.zip(id_dispositivo).map_or_else(
            || "sconosciuto".into(),
            |(v, d)| format!("{v}:{d}").to_ascii_lowercase(),
        );
        Some(Dispositivo {
            tipo,
            nome: stringa_non_vuota(nome.trim()).unwrap_or_else(|| "sconosciuto".into()),
            pci,
            driver: stringa_non_vuota(self.driver).unwrap_or_else(|| "nessuno".into()),
            classe: classe.to_owned(),
        })
    }
}

fn separa_id(valore: &str) -> (&str, Option<&str>) {
    if let Some((nome, codice)) = valore.strip_suffix(']').and_then(|s| s.rsplit_once('['))
        && codice.len() == 4
        && codice.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        (nome.trim_end(), Some(codice))
    } else {
        (valore, None)
    }
}

fn raccogli_avvisi(
    dispositivi: &[Dispositivo],
    secure_boot: &str,
    uefi: bool,
    virtuale: Option<&str>,
) -> Vec<String> {
    let mut avvisi = Vec::new();
    for dispositivo in dispositivi {
        if dispositivo.tipo != "Disco" && dispositivo.driver == "nessuno" {
            avvisi.push(testo!(
                "{tipo} senza driver: {nome} [{pci}].",
                "{tipo} without a driver: {nome} [{pci}].",
                tipo = dispositivo.tipo_testo(),
                nome = dato_dispositivo_testo(&dispositivo.nome),
                pci = dato_dispositivo_testo(&dispositivo.pci)
            ));
        }
    }
    if dispositivi.iter().any(|dispositivo| {
        dispositivo.pci.starts_with("10de:") && dispositivo.driver.eq_ignore_ascii_case("nouveau")
    }) {
        avvisi.push(testo!(
            "Scheda NVIDIA con driver nouveau: funziona con il driver libero, la variante NVIDIA non è ancora disponibile.",
            "NVIDIA card with the nouveau driver: it works with the free driver, the NVIDIA variant is not available yet."
        ));
    }
    if dispositivi
        .iter()
        .any(|dispositivo| dispositivo.classe == "0104")
    {
        avvisi.push(testo!(
            "Controller dei dischi in modalità RAID: se Windows usa Intel RST o VMD l'installatore potrebbe non vedere il disco.",
            "Disk controller in RAID mode: if Windows uses Intel RST or VMD the installer may not see the disk."
        ));
    }
    if secure_boot == "spento" {
        avvisi.push(testo!("Secure Boot è spento.", "Secure Boot is disabled."));
    }
    if !uefi {
        avvisi.push(testo!("L'avvio non è UEFI.", "The boot is not UEFI."));
    }
    if virtuale == Some("qemu") {
        avvisi.push(testo!(
            "Macchina virtuale emulata senza accelerazione hardware: il sistema è lento. Attiva l'accelerazione (KVM, WHPX o Hypervisor.framework) o, se il processore è diverso, usa una scheda video virtio con OpenGL (VirGL).",
            "Virtual machine emulated without hardware acceleration: the system is slow. Enable acceleration (KVM, WHPX or Hypervisor.framework) or, if the processor is different, use a virtio video card with OpenGL (VirGL)."
        ));
    }
    avvisi
}

impl Riepilogo {
    fn stampa(&self) {
        let sconosciuto = testo_statico!("sconosciuto", "unknown");
        let sconosciuta = testo_statico!("sconosciuta", "unknown");
        println!(
            "{}: {}",
            testo_statico!("Sistema", "System"),
            self.sistema.as_deref().unwrap_or(sconosciuto)
        );
        println!(
            "{}: {}",
            testo_statico!("Versione", "Version"),
            self.versione.as_deref().unwrap_or(sconosciuta)
        );
        println!("Kernel: {}", self.kernel.as_deref().unwrap_or(sconosciuto));
        println!(
            "{}: {}",
            testo_statico!("Processore", "Processor"),
            self.processore.as_deref().unwrap_or(sconosciuto)
        );
        let processori = testo_statico!("Processori logici", "Logical processors");
        match self.processori_logici {
            Some(numero) => println!("{processori}: {numero}"),
            None => println!("{processori}: {}", testo_statico!("sconosciuti", "unknown")),
        }
        match self.ram_byte {
            Some(byte) => println!("RAM: {}", dimensione_leggibile(u128::from(byte))),
            None => println!("RAM: {sconosciuta}"),
        }
        println!(
            "{}: {}",
            testo_statico!("Avvio", "Boot"),
            if self.uefi { "UEFI" } else { "BIOS" }
        );
        let secure_boot = match self.secure_boot {
            "attivo" => testo_statico!("attivo", "enabled"),
            "spento" => testo_statico!("spento", "disabled"),
            _ => sconosciuto,
        };
        println!("Secure Boot: {secure_boot}");
        let tpm = if self.tpm {
            testo_statico!("presente", "present")
        } else {
            testo_statico!("assente", "absent")
        };
        println!("TPM: {tpm}");
        println!(
            "{}: {}",
            testo_statico!("Macchina virtuale", "Virtual machine"),
            self.virtuale.as_deref().unwrap_or(sconosciuto)
        );
        let dispositivi = testo_statico!("Dispositivi", "Devices");
        let nessuno = testo_statico!("nessuno", "none");
        match self.dispositivi.as_deref() {
            None => println!("{dispositivi}: {sconosciuto}"),
            Some([]) => println!("{dispositivi}: {nessuno}"),
            Some(elenco) => {
                println!("{dispositivi}:");
                for dispositivo in elenco {
                    let driver = match dispositivo.driver.as_str() {
                        "nessuno" => nessuno,
                        valore => dato_dispositivo_testo(valore),
                    };
                    println!(
                        "  {}  {} [{}]  driver: {driver}",
                        dispositivo.tipo_testo(),
                        dato_dispositivo_testo(&dispositivo.nome),
                        dato_dispositivo_testo(&dispositivo.pci)
                    );
                }
            }
        }
        if !self.avvisi.is_empty() {
            println!("{}:", testo_statico!("Avvisi", "Warnings"));
            for avviso in &self.avvisi {
                println!("  - {avviso}");
            }
        }
    }
}
