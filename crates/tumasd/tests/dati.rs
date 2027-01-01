use std::{fs, path::Path};

fn leggi_dato(nome: &str) -> String {
    let percorso = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("dati")
        .join(nome);
    fs::read_to_string(&percorso)
        .unwrap_or_else(|errore| panic!("Impossibile leggere {}: {errore}", percorso.display()))
}

fn righe(testo: &str) -> impl Iterator<Item = &str> {
    testo.lines().map(str::trim).filter(|riga| !riga.is_empty())
}

fn verifica_direttive(testo: &str, sezione: &str, attese: &[(&str, &str)]) {
    let direttive: Vec<_> = righe(testo)
        .skip_while(|riga| *riga != sezione)
        .skip(1)
        .take_while(|riga| !riga.starts_with('['))
        .filter_map(|riga| riga.split_once('='))
        .collect();

    for (chiave, valore) in attese {
        let valori: Vec<_> = direttive
            .iter()
            .filter(|(nome, _)| nome.trim() == *chiave)
            .map(|(_, valore)| valore.trim())
            .collect();
        assert_eq!(valori, [*valore], "{sezione}: {chiave}");
    }
}

fn interno<'a>(testo: &'a str, apertura: &str, chiusura: &str) -> &'a str {
    let (_, resto) = testo
        .split_once(apertura)
        .unwrap_or_else(|| panic!("Manca {apertura}"));
    let (contenuto, _) = resto
        .split_once(chiusura)
        .unwrap_or_else(|| panic!("Manca {chiusura} dopo {apertura}"));
    contenuto
}

#[test]
fn unita_systemd() {
    let unita = leggi_dato("tumasd.service");
    verifica_direttive(
        &unita,
        "[Unit]",
        &[(
            "Description",
            "Servizio di Tumas OS per aggiornamenti e tema di avvio",
        )],
    );
    verifica_direttive(
        &unita,
        "[Service]",
        &[
            ("Type", "dbus"),
            ("BusName", "net.tumas.Tumasd1"),
            ("ExecStart", "/usr/libexec/tumasd"),
            ("NoNewPrivileges", "yes"),
            ("LockPersonality", "yes"),
            ("RestrictRealtime", "yes"),
            ("SystemCallArchitectures", "native"),
            ("ProtectHostname", "yes"),
            ("ProtectClock", "yes"),
            ("UMask", "0022"),
        ],
    );
    assert!(!righe(&unita).any(|riga| riga == "[Install]"));
    for (chiave, valore) in righe(&unita).filter_map(|riga| riga.split_once('=')) {
        let chiave = chiave.trim();
        assert!(
            !matches!(
                chiave,
                "ProtectHome"
                    | "PrivateDevices"
                    | "PrivateTmp"
                    | "CapabilityBoundingSet"
                    | "SystemCallFilter"
                    | "RestrictNamespaces"
                    | "RestrictSUIDSGID"
                    | "WantedBy"
            ),
            "Direttiva inattesa: {chiave}"
        );
        assert_ne!((chiave, valore.trim()), ("ProtectSystem", "strict"));
    }
}

#[test]
fn attivazione_dbus() {
    let attivazione = leggi_dato("net.tumas.Tumasd1.service");
    verifica_direttive(
        &attivazione,
        "[D-BUS Service]",
        &[
            ("Name", "net.tumas.Tumasd1"),
            ("Exec", "/usr/libexec/tumasd"),
            ("User", "root"),
            ("SystemdService", "tumasd.service"),
        ],
    );
}

#[test]
fn politica_del_bus() {
    let politica = leggi_dato("net.tumas.Tumasd1.conf");
    let regole = interno(&politica, "<busconfig>", "</busconfig>");
    assert_eq!(
        righe(regole).collect::<Vec<_>>(),
        [
            r#"<policy user="root">"#,
            r#"<allow own="net.tumas.Tumasd1"/>"#,
            "</policy>",
            r#"<policy context="default">"#,
            r#"<deny own="net.tumas.Tumasd1"/>"#,
            r#"<allow send_destination="net.tumas.Tumasd1" send_interface="net.tumas.Tumasd1"/>"#,
            "</policy>",
        ]
    );
}

#[test]
fn azioni_polkit() {
    let politica = leggi_dato("net.tumas.tumasd.policy");
    assert!(politica.ends_with('\n'));
    assert!(!politica.contains("auth_self"));
    let configurazione = interno(&politica, "<policyconfig>", "</policyconfig>");
    assert_eq!(interno(configurazione, "<vendor>", "</vendor>"), "Tumas OS");
    assert_eq!(
        interno(configurazione, "<vendor_url>", "</vendor_url>"),
        "https://tumas.net"
    );
    assert_eq!(configurazione.matches("<action ").count(), 4);

    for (id, testo_descrizione) in [
        ("net.tumas.tumasd.aggiorna", "Aggiornare"),
        ("net.tumas.tumasd.torna-indietro", "Tornare"),
        ("net.tumas.tumasd.tema-avvio", "Modificare"),
        ("net.tumas.tumasd.librerie", "Gestire"),
    ] {
        let azione = interno(
            configurazione,
            &format!(r#"<action id="{id}">"#),
            "</action>",
        );
        let descrizione = interno(azione, "<description>", "</description>");
        assert!(descrizione.contains(testo_descrizione), "{id}: descrizione");
        let messaggio = interno(azione, "<message>", "</message>");
        assert!(messaggio.contains("amministratore"), "{id}: messaggio");
        assert!(messaggio.contains("autorizzare"), "{id}: messaggio");
        let predefiniti = interno(azione, "<defaults>", "</defaults>");
        assert_eq!(
            righe(predefiniti).collect::<Vec<_>>(),
            [
                "<allow_any>auth_admin</allow_any>",
                "<allow_inactive>auth_admin</allow_inactive>",
                "<allow_active>auth_admin_keep</allow_active>",
            ],
            "{id}: autorizzazioni predefinite"
        );
    }
}
