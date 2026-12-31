use std::{fs, path::Path, process::Command};

pub fn crea_programma(percorso: &Path, contenuto: &str) {
    let mut sorgente = percorso.to_path_buf();
    sorgente.as_mut_os_string().push(".sorgente");
    fs::write(&sorgente, contenuto)
        .unwrap_or_else(|errore| panic!("Scrittura di {} fallita: {errore}", sorgente.display()));

    // Un figlio di un altro thread può ereditare il descrittore aperto in scrittura.
    // Lasciamo che install scriva l'eseguibile e termini prima di usarlo, evitando ETXTBSY.
    let esito = Command::new("install")
        .args(["-m", "700", "--"])
        .arg(&sorgente)
        .arg(percorso)
        .output();
    let rimozione = fs::remove_file(&sorgente);
    let esito = esito.unwrap_or_else(|errore| {
        panic!(
            "Avvio di install per {} fallito: {errore}",
            percorso.display()
        )
    });
    assert!(
        esito.status.success(),
        "install per {} fallito ({}): {}",
        percorso.display(),
        esito.status,
        String::from_utf8_lossy(&esito.stderr),
    );
    rimozione
        .unwrap_or_else(|errore| panic!("Rimozione di {} fallita: {errore}", sorgente.display()));
}
