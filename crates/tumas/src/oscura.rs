use std::net::{Ipv4Addr, Ipv6Addr};

#[derive(Default)]
pub(crate) struct Segreti {
    pub(crate) utenti: Vec<String>,
    pub(crate) host: Vec<String>,
    pub(crate) reti: Vec<String>,
    pub(crate) macchina: String,
}

const SEGNAPOSTO: &str = "<user> <host> <network> <ip> <mac> <email> <machine-id>";

pub(crate) fn analizza_passwd(testo: &str) -> Vec<String> {
    testo
        .lines()
        .filter_map(|riga| {
            let mut campi = riga.split(':');
            let nome = campi.next()?.trim();
            let uid = campi.nth(1)?.parse::<u32>().ok()?;
            let gecos = campi.nth(1)?.split(',').next()?.trim();
            (1000..=59999).contains(&uid).then_some([nome, gecos])
        })
        .flatten()
        .filter(|nome| !nome.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(crate) fn analizza_nmcli(testo: &str) -> Vec<String> {
    testo
        .lines()
        .filter_map(|riga| {
            let mut caratteri = riga.char_indices();
            let mut nome = String::new();
            while let Some((indice, carattere)) = caratteri.next() {
                match carattere {
                    '\\' => nome.push(caratteri.next()?.1),
                    ':' => {
                        let tipo = &riga[indice + 1..];
                        return (!nome.is_empty()
                            && matches!(tipo, "802-11-wireless" | "vpn" | "wireguard"))
                        .then_some(nome);
                    }
                    _ => nome.push(carattere),
                }
            }
            None
        })
        .collect()
}

pub(crate) fn oscura(testo: &str, segreti: &Segreti) -> String {
    let testo = sui_segmenti(testo, oscura_email);
    let testo = oscura_indirizzi(&testo, indirizzo_ip);
    let testo = oscura_indirizzi(&testo, indirizzo_mac);
    let testo = if segreti.macchina.is_empty() {
        testo
    } else {
        sui_segmenti(&testo, |parte, risultato| {
            risultato.push_str(&parte.replace(&segreti.macchina, "<machine-id>"));
        })
    };
    let mut nomi = Vec::new();
    for (valori, segnaposto) in [
        (&segreti.utenti, "<user>"),
        (&segreti.host, "<host>"),
        (&segreti.reti, "<network>"),
    ] {
        for nome in valori.iter().filter(|nome| !nome.is_empty()) {
            let minuscolo: String = nome.chars().flat_map(char::to_lowercase).collect();
            nomi.push((nome.chars().count(), minuscolo, segnaposto));
        }
    }
    nomi.sort_by_key(|(lunghezza, _, _)| std::cmp::Reverse(*lunghezza));
    sui_segmenti(&testo, |parte, risultato| {
        oscura_nomi(parte, &nomi, risultato)
    })
}

fn sui_segmenti(testo: &str, mut oscura: impl FnMut(&str, &mut String)) -> String {
    let mut risultato = String::with_capacity(testo.len());
    let mut inizio = 0;
    for (indice, _) in testo.match_indices('<') {
        let resto = &testo[indice..];
        if let Some(segnaposto) = SEGNAPOSTO
            .split_ascii_whitespace()
            .find(|p| resto.starts_with(p))
        {
            oscura(&testo[inizio..indice], &mut risultato);
            risultato.push_str(segnaposto);
            inizio = indice + segnaposto.len();
        }
    }
    oscura(&testo[inizio..], &mut risultato);
    risultato
}

fn parola(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn nome_email(c: char) -> bool {
    parola(c) || ".%+-'".contains(c)
}

fn oscura_email(testo: &str, risultato: &mut String) {
    let mut inizio = 0;
    for (chiocciola, _) in testo.match_indices('@') {
        let prima = &testo[inizio..chiocciola];
        let dopo = &testo[chiocciola + 1..];
        let host = dopo
            .split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '-'))
            .next()
            .unwrap_or_default()
            .trim_end_matches('.');
        let campo = prima
            .rsplit(|c: char| c.is_whitespace() || "/@<>\"[]\\".contains(c))
            .next()
            .unwrap_or_default();
        let credenziali = campo.split_once(':').and_then(|(nome, segreto)| {
            let nome = nome.rsplit(|c| !nome_email(c)).next().unwrap_or_default();
            (!nome.is_empty() && !segreto.is_empty())
                .then(|| &campo[campo.len() - nome.len() - segreto.len() - 1..])
        });
        let (sinistra, destra) = if let Some(credenziali) = credenziali
            && !host.is_empty()
        {
            (credenziali, host)
        } else if let Some(credenziali) = credenziali
            && let Some((ip, _)) = dopo.strip_prefix('[').and_then(|s| s.split_once(']'))
            && ip.parse::<Ipv6Addr>().is_ok()
        {
            (credenziali, &dopo[..ip.len() + 2])
        } else {
            let Some((_, tld)) = host.rsplit_once('.') else {
                continue;
            };
            let tipi_unita =
                "service socket device mount automount swap target path timer slice scope";
            if tld.len() < 2
                || !tld.bytes().all(|b| b.is_ascii_alphabetic())
                || tipi_unita.split_ascii_whitespace().any(|tipo| tipo == tld)
            {
                continue;
            }
            let nome = prima.rsplit(|c| !nome_email(c)).next().unwrap_or_default();
            if nome.is_empty() {
                continue;
            }
            (nome, host)
        };
        risultato.push_str(&testo[inizio..chiocciola - sinistra.len()]);
        risultato.push_str("<email>");
        inizio = chiocciola + 1 + destra.len();
    }
    risultato.push_str(&testo[inizio..]);
}

fn oscura_indirizzi(
    testo: &str,
    riconosci: for<'a> fn(&str, &'a str) -> Option<(usize, &'a str)>,
) -> String {
    sui_segmenti(testo, |parte, risultato| {
        let mut inizio = 0;
        for (indice, _) in parte.char_indices() {
            if indice < inizio || parte[..indice].ends_with(char::is_alphanumeric) {
                continue;
            }
            if let Some((lunghezza, sostituto)) = riconosci(&parte[..indice], &parte[indice..]) {
                risultato.push_str(&parte[inizio..indice]);
                risultato.push_str(sostituto);
                inizio = indice + lunghezza;
            }
        }
        risultato.push_str(&parte[inizio..]);
    })
}

fn indirizzo_ip<'a>(prima: &str, resto: &'a str) -> Option<(usize, &'a str)> {
    if !resto.as_bytes()[0].is_ascii_hexdigit() && !resto.starts_with("::") {
        return None;
    }
    // I candidati sono ASCII: ogni indice fino al limite è un confine UTF-8.
    let limite = resto
        .bytes()
        .take(45)
        .take_while(|b| b.is_ascii_hexdigit() || matches!(b, b':' | b'.'))
        .count();
    for fine in (2..=limite).rev() {
        let (candidato, dopo) = resto.split_at(fine);
        if dopo.starts_with(char::is_alphanumeric)
            || dopo
                .strip_prefix('.')
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
        {
            continue;
        }
        let conserva = if let Ok(ip) = candidato.parse::<Ipv6Addr>() {
            if candidato.split(':').all(|gruppo| gruppo.len() == 2) {
                continue; // Le catene di coppie spettano al passaggio dei MAC.
            }
            ip.is_loopback() || ip.is_unspecified()
        } else if let Ok(ip) = candidato.parse::<Ipv4Addr>() {
            if prima
                .strip_suffix('.')
                .is_some_and(|s| s.ends_with(|c: char| c.is_ascii_digit()))
            {
                continue;
            }
            ip.is_loopback() || ip.is_unspecified()
        } else {
            continue;
        };
        return Some((fine, if conserva { candidato } else { "<ip>" }));
    }
    None
}

fn indirizzo_mac<'a>(_: &str, resto: &'a str) -> Option<(usize, &'a str)> {
    let [primo, secondo, separatore @ (b':' | b'-' | b'_'), ..] = resto.as_bytes() else {
        return None;
    };
    if !primo.is_ascii_hexdigit() || !secondo.is_ascii_hexdigit() {
        return None;
    }
    let mut fine = 2;
    for [sep, a, b] in resto.as_bytes()[2..].as_chunks::<3>().0 {
        if sep != separatore || !a.is_ascii_hexdigit() || !b.is_ascii_hexdigit() {
            break;
        }
        fine += 3;
    }
    if fine >= 17 && resto[fine..].starts_with(char::is_alphanumeric) {
        fine -= 3;
    }
    (fine >= 17).then_some((fine, "<mac>"))
}

fn oscura_nomi(testo: &str, nomi: &[(usize, String, &str)], risultato: &mut String) {
    let mut inizio = 0;
    let mut dopo_parola = false;
    for (indice, carattere) in testo.char_indices() {
        if indice >= inizio && !dopo_parola {
            let resto = &testo[indice..];
            if let Some((fine, segnaposto)) = nomi.iter().find_map(|(_, nome, segnaposto)| {
                let lunghezza = lunghezza_prefisso(resto, nome)?;
                (!resto[lunghezza..].starts_with(parola))
                    .then_some((indice + lunghezza, segnaposto))
            }) {
                risultato.push_str(&testo[inizio..indice]);
                risultato.push_str(segnaposto);
                inizio = fine;
            }
        }
        dopo_parola = parola(carattere);
    }
    risultato.push_str(&testo[inizio..]);
}

fn lunghezza_prefisso(testo: &str, mut nome: &str) -> Option<usize> {
    for (indice, carattere) in testo.char_indices() {
        for minuscola in carattere.to_lowercase() {
            nome = nome.strip_prefix(minuscola)?;
        }
        if nome.is_empty() {
            return Some(indice + carattere.len_utf8());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomi_interi_senza_distinzione_di_maiuscole() {
        let segreti = Segreti {
            utenti: ["lù", "Lù Rossi", "x", "user", "host", ""]
                .map(str::to_owned)
                .into(),
            host: vec!["pc-di-lù".into()],
            reti: vec!["Casa:Fibra".into()],
            ..Segreti::default()
        };
        assert_eq!(
            oscura(
                "LÙ ROSSI, Lù; x x_y ex (PC-DI-LÙ) casa:fibra alù lù2 user host <user> <host>",
                &segreti
            ),
            "<user>, <user>; <user> x_y ex (<host>) <network> alù lù2 <user> <user> <user> <host>"
        );
    }

    #[test]
    fn ip_interi_con_suffissi_e_parentesi() {
        assert_eq!(
            oscura(
                "192.0.2.10:8080 192.0.2.0/24 [2001:db8::1]:443 fe80::1%eth0 2001:db8::/32 ::ffff:192.0.2.1 2001:db8:00:11:22:33:44:55 192.0.2.1.",
                &Segreti::default()
            ),
            "<ip>:8080 <ip>/24 [<ip>]:443 <ip>%eth0 <ip>/32 <ip> <ip> <ip>."
        );
        let invariati = "127.0.0.1 127.255.0.1:99 127.0.0.1: rifiutato 0.0.0.0 ::1 ::1: rifiutato :: 0.5.5.20261217 08:45:43 08:45:43: 0000:01:00.0 0000:01:00.0: errore x192.0.2.1 192.0.2.1xyz 192.0.2.1.234 [2001:db8::g] è192.0.2.1 std::fmt::Display KWin::Effect 2026-12-17 7.3.9-300.fc45 123e4567-e89b-12d3-a456-426614174000";
        assert_eq!(oscura(invariati, &Segreti::default()), invariati);
    }

    #[test]
    fn indirizzi_dentro_il_testo() {
        for (ingresso, atteso) in [
            ("192.0.2.11: Connection refused", "<ip>: Connection refused"),
            ("192.0.2.12:abc", "<ip>:abc"),
            ("192.0.2.13:53: timeout", "<ip>:53: timeout"),
            ("192.0.2.14-192.0.2.15", "<ip>-<ip>"),
            ("log_192.0.2.1_x", "log_<ip>_x"),
            ("192.0.2.1.log", "<ip>.log"),
            ("192.0.2.1.", "<ip>."),
            ("192.0.2.1.example", "<ip>.example"),
            ("2001:db8::17: unreachable", "<ip>: unreachable"),
            ("addr:2001:db8::1", "addr:<ip>"),
            ("«192.0.2.1»", "«<ip>»"),
            ("1:2:3:4:5:6:7:8:9", "<ip>:9"),
            ("02:aa:bb:cc:dd:18: motivo", "<mac>: motivo"),
            ("wlan0:02:aa:bb:cc:dd:18", "wlan0:<mac>"),
            ("dev_02_AA_BB_CC_DD_19", "dev_<mac>"),
            ("MAC=02:aa:bb:cc:dd:21:02:aa:bb:cc:dd:22:08:00", "MAC=<mac>"),
            ("00:aa:bb:cc:dd:ee:ff", "<mac>"),
            ("00-aa-bb-cc-dd-ee-ff", "<mac>"),
            (
                "📌ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255📌",
                "📌<ip>📌",
            ),
        ] {
            assert_eq!(oscura(ingresso, &Segreti::default()), atteso, "{ingresso}");
        }
    }

    #[test]
    fn mac_con_separatore_coerente() {
        let invariati = "a00:aa:bb:cc:dd:ee 00-aa:bb-cc-dd-ee";
        let testo = format!("(00:aa:BB:cc:dd:ee) 00-aa-bb-cc-dd-ee {invariati}");
        assert_eq!(
            oscura(&testo, &Segreti::default()),
            format!("(<mac>) <mac> {invariati}")
        );
    }

    #[test]
    fn credenziali_email_e_unita_systemd() {
        let unita = "user@1000.service getty@tty1.service systemd-coredump@0-1-2.service";
        let testo = format!(
            "https://nome:segreto@esempio.test:443/x chiave=nome:s3cr!t==@host nome:pw@[2001:db8::1] Nome+Cognome@esempio.test. {unita}"
        );
        assert_eq!(
            oscura(&testo, &Segreti::default()),
            format!("https://<email>:443/x chiave=<email> <email> <email>. {unita}")
        );
    }

    #[test]
    fn identificativo_e_valori_vuoti() {
        let segreti = Segreti {
            macchina: "0123456789abcdef".into(),
            ..Segreti::default()
        };
        assert_eq!(
            oscura("ID=0123456789abcdef <machine-id>", &segreti),
            "ID=<machine-id> <machine-id>"
        );
        assert_eq!(oscura("testo", &Segreti::default()), "testo");
        assert_eq!(oscura("", &segreti), "");
    }

    #[test]
    fn analizza_il_passwd() {
        let testo = "root:x:0:0:Root:/root:/bin/sh\nmario:x:1000:1000: Mario Rossi ,ufficio:/home/mario:/bin/sh\nanna:x:59999:42::/:/bin/sh\nnobody:x:60000:42:Ospite:/:/bin/sh\nnon-valido:x:abc:42:Nome:/:/bin/sh";
        assert_eq!(analizza_passwd(testo), ["mario", "Mario Rossi", "anna"]);
    }

    #[test]
    fn analizza_le_reti_anche_con_escape() {
        let testo = "Casa\\:Fibra:802-11-wireless\nAzienda:vpn\nUfficio\\\\Nord:wireguard\nCablata:802-3-ethernet\nEscapato\\:vpn\n:vpn";
        assert_eq!(
            analizza_nmcli(testo),
            ["Casa:Fibra", "Azienda", "Ufficio\\Nord"]
        );
    }
}
