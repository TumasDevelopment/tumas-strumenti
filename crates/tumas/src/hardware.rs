use std::{
    fs,
    process::{ExitCode, Stdio},
};

use anyhow::Result;
use serde::Serialize;

use crate::{
    compat::{comando_sostituibile, descrivi_uscita, dimensione_leggibile, leggi_ram, percorso},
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

pub(crate) fn mostra(json: bool) -> Result<ExitCode> {
    let mut errori = Vec::new();
    let (sistema, versione) = dato(leggi_sistema(), &mut errori).unwrap_or_default();
    let kernel = dato(
        fs::read_to_string(percorso("/proc/sys/kernel/osrelease"))
            .map_err(|errore| format!("impossibile leggere il kernel: {errore}")),
        &mut errori,
    )
    .and_then(|testo| stringa_non_vuota(testo.trim()));
    let (processore, processori_logici) = dato(leggi_processore(), &mut errori)
        .map_or((None, None), |(modello, numero)| (modello, Some(numero)));
    let ram_byte = dato(leggi_ram(), &mut errori);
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
        println!("{}", serde_json::to_string_pretty(&riepilogo)?);
    } else {
        riepilogo.stampa();
    }
    for errore in errori {
        eprintln!("Avviso: {errore}");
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

fn stringa_non_vuota(valore: &str) -> Option<String> {
    (!valore.is_empty()).then(|| valore.to_owned())
}

fn leggi_sistema() -> Result<(Option<String>, Option<String>), String> {
    let testo = fs::read_to_string(percorso("/etc/os-release"))
        .map_err(|errore| format!("impossibile leggere /etc/os-release: {errore}"))?;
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
    let testo = fs::read_to_string(percorso("/proc/cpuinfo"))
        .map_err(|errore| format!("impossibile leggere il processore: {errore}"))?;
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
        .map_err(|errore| format!("mokutil non è disponibile: {errore}"))?;
    let testo = String::from_utf8_lossy(&output.stdout);
    if testo.contains("SecureBoot enabled") {
        Ok("attivo")
    } else if testo.contains("SecureBoot disabled") {
        Ok("spento")
    } else if !output.status.success() {
        Err(format!(
            "impossibile leggere Secure Boot: {}",
            descrivi_uscita(output.status, "mokutil")
        ))
    } else {
        Err(format!(
            "risposta di mokutil non riconosciuta: «{}».",
            testo.trim()
        ))
    }
}

fn leggi_macchina_virtuale() -> Result<String, String> {
    let output = comando_sostituibile("TUMAS_SYSTEMD_DETECT_VIRT", "systemd-detect-virt")
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| format!("systemd-detect-virt non è disponibile: {errore}"))?;
    let testo = String::from_utf8_lossy(&output.stdout);
    let testo = testo.trim();
    if testo == "none" || (output.status.success() && !testo.is_empty()) {
        Ok(testo.to_owned())
    } else {
        Err(format!(
            "impossibile rilevare la macchina virtuale: {}",
            descrivi_uscita(output.status, "systemd-detect-virt")
        ))
    }
}

fn leggi_dispositivi() -> Result<Vec<Dispositivo>, String> {
    let output = comando_sostituibile("TUMAS_LSPCI", "lspci")
        .arg("-vmmnnk")
        .stdin(Stdio::null())
        .output()
        .map_err(|errore| {
            format!("impossibile leggere i dispositivi: lspci non è disponibile: {errore}")
        })?;
    if !output.status.success() {
        return Err(format!(
            "impossibile leggere i dispositivi: {}",
            descrivi_uscita(output.status, "lspci")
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
            avvisi.push(format!(
                "{} senza driver: {} [{}].",
                dispositivo.tipo, dispositivo.nome, dispositivo.pci
            ));
        }
    }
    if dispositivi.iter().any(|dispositivo| {
        dispositivo.pci.starts_with("10de:") && dispositivo.driver.eq_ignore_ascii_case("nouveau")
    }) {
        avvisi.push(
            "Scheda NVIDIA con driver nouveau: funziona con il driver libero, la variante NVIDIA non è ancora disponibile.".into(),
        );
    }
    if dispositivi
        .iter()
        .any(|dispositivo| dispositivo.classe == "0104")
    {
        avvisi.push(
            "Controller dei dischi in modalità RAID: se Windows usa Intel RST o VMD l'installatore potrebbe non vedere il disco.".into(),
        );
    }
    if secure_boot == "spento" {
        avvisi.push("Secure Boot è spento.".into());
    }
    if !uefi {
        avvisi.push("L'avvio non è UEFI.".into());
    }
    if virtuale == Some("qemu") {
        avvisi.push(
            "Macchina virtuale emulata senza accelerazione hardware: il sistema è lento. Attiva l'accelerazione (KVM, WHPX o Hypervisor.framework) o, se il processore è diverso, usa una scheda video virtio con OpenGL (VirGL).".into(),
        );
    }
    avvisi
}

impl Riepilogo {
    fn stampa(&self) {
        println!(
            "Sistema: {}",
            self.sistema.as_deref().unwrap_or("sconosciuto")
        );
        println!(
            "Versione: {}",
            self.versione.as_deref().unwrap_or("sconosciuta")
        );
        println!(
            "Kernel: {}",
            self.kernel.as_deref().unwrap_or("sconosciuto")
        );
        println!(
            "Processore: {}",
            self.processore.as_deref().unwrap_or("sconosciuto")
        );
        match self.processori_logici {
            Some(numero) => println!("Processori logici: {numero}"),
            None => println!("Processori logici: sconosciuti"),
        }
        match self.ram_byte {
            Some(byte) => println!("RAM: {}", dimensione_leggibile(u128::from(byte))),
            None => println!("RAM: sconosciuta"),
        }
        println!("Avvio: {}", if self.uefi { "UEFI" } else { "BIOS" });
        println!("Secure Boot: {}", self.secure_boot);
        println!("TPM: {}", if self.tpm { "presente" } else { "assente" });
        let virtuale = match self.virtuale.as_deref() {
            Some("none") => "nessuna",
            Some(valore) => valore,
            None => "sconosciuto",
        };
        println!("Macchina virtuale: {virtuale}");
        match self.dispositivi.as_deref() {
            None => println!("Dispositivi: sconosciuto"),
            Some([]) => println!("Dispositivi: nessuno"),
            Some(dispositivi) => {
                println!("Dispositivi:");
                for dispositivo in dispositivi {
                    println!(
                        "  {}  {} [{}]  driver: {}",
                        dispositivo.tipo, dispositivo.nome, dispositivo.pci, dispositivo.driver
                    );
                }
            }
        }
        if !self.avvisi.is_empty() {
            println!("Avvisi:");
            for avviso in &self.avvisi {
                println!("  - {avviso}");
            }
        }
    }
}
