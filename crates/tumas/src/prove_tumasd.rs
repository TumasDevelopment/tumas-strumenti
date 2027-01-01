use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use super::*;
use crate::{
    librerie::{esegui_installa_librerie, esegui_rimuovi_librerie},
    lingua::{Lingua, forza_lingua},
    theme::esegui_tema_avvio,
};

struct LinguaDiProva;

impl LinguaDiProva {
    fn imposta(lingua: Lingua) -> Self {
        forza_lingua(Some(lingua));
        Self
    }
}

impl Drop for LinguaDiProva {
    fn drop(&mut self) {
        forza_lingua(None);
    }
}

#[derive(Default)]
struct ClientFinto {
    chiamate: Vec<String>,
    registro: Option<Rc<RefCell<Vec<String>>>>,
    errore_metodo: Option<Error>,
    esito: Option<Result<EsitoOperazione>>,
    ultimo_id: u64,
}

impl ClientFinto {
    fn registra(&mut self, chiamata: String) {
        if let Some(registro) = &self.registro {
            registro.borrow_mut().push(chiamata.clone());
        }
        self.chiamate.push(chiamata);
    }

    fn registra_metodo(&mut self, chiamata: String) -> Result<u64> {
        self.registra(chiamata);
        match self.errore_metodo.take() {
            Some(errore) => Err(traduci_errore(errore)),
            None => {
                self.ultimo_id += 1;
                Ok(self.ultimo_id)
            }
        }
    }
}

impl ClientTumasd for ClientFinto {
    fn iscrivi_operazione_finita(&mut self) -> Result<()> {
        self.registra("iscrivi".into());
        Ok(())
    }

    fn aggiorna(&mut self) -> Result<u64> {
        self.registra_metodo("aggiorna".into())
    }

    fn torna_indietro(&mut self) -> Result<u64> {
        self.registra_metodo("torna_indietro".into())
    }

    fn imposta_tema_avvio(&mut self, palette: &str, variante: &str) -> Result<u64> {
        self.registra_metodo(format!("imposta_tema_avvio:{palette}:{variante}"))
    }

    fn installa_librerie(&mut self, gruppi: &[&str]) -> Result<u64> {
        self.registra_metodo(format!("installa_librerie:{}", gruppi.join(":")))
    }

    fn rimuovi_librerie(&mut self, gruppi: &[&str]) -> Result<u64> {
        self.registra_metodo(format!("rimuovi_librerie:{}", gruppi.join(":")))
    }

    fn attendi_operazione_finita(&mut self, id: u64, operazione: &str) -> Result<EsitoOperazione> {
        self.registra(format!("attendi:{id}:{operazione}"));
        self.esito
            .take()
            .unwrap_or_else(|| Ok(esito(id, operazione, true, "")))
    }
}

fn esito(id: u64, operazione: &str, riuscita: bool, messaggio: &str) -> EsitoOperazione {
    EsitoOperazione {
        id,
        operazione: operazione.into(),
        riuscita,
        messaggio: messaggio.into(),
    }
}

#[test]
fn aggiorna_e_attende_il_segnale() {
    let _lingua = LinguaDiProva::imposta(Lingua::Italiano);
    let mut client = ClientFinto::default();
    let checksum = Cell::new("prima");
    assert_eq!(
        esegui_aggiorna(&mut client, || Ok(Some(checksum.replace("dopo").into()))).unwrap(),
        "Aggiornamento preparato. Sarà attivo dal prossimo riavvio."
    );
    assert_eq!(
        client.chiamate,
        ["iscrivi", "aggiorna", "attendi:1:aggiornamento"]
    );
}

#[test]
fn torna_indietro_e_attende_il_segnale() {
    let _lingua = LinguaDiProva::imposta(Lingua::Italiano);
    let mut client = ClientFinto {
        ultimo_id: 1,
        ..Default::default()
    };
    assert_eq!(
        esegui_torna_indietro(&mut client, || Ok(false)).unwrap(),
        "Ritorno alla versione precedente preparato. Sarà attivo dal prossimo riavvio."
    );
    assert_eq!(
        client.chiamate,
        [
            "iscrivi",
            "torna_indietro",
            "attendi:2:ritorno alla versione precedente"
        ]
    );
}

#[test]
fn conferma_aggiornamento_e_rollback_in_inglese() {
    let _lingua = LinguaDiProva::imposta(Lingua::Inglese);
    let mut client = ClientFinto::default();
    let checksum = Cell::new("prima");
    assert_eq!(
        esegui_aggiorna(&mut client, || Ok(Some(checksum.replace("dopo").into()))).unwrap(),
        "Update prepared. It will take effect after the next reboot."
    );
    assert_eq!(
        esegui_torna_indietro(&mut client, || Ok(false)).unwrap(),
        "Rollback to the previous version prepared. It will take effect after the next reboot."
    );
}

#[test]
fn sceglie_il_messaggio_di_rollback_dopo_il_segnale() {
    for (lingua, in_uso, preparato) in [
        (
            Lingua::Italiano,
            "La versione in uso adesso partirà anche ai prossimi riavvii.",
            "Ritorno alla versione precedente preparato. Sarà attivo dal prossimo riavvio.",
        ),
        (
            Lingua::Inglese,
            "The version in use now will also start after the next reboots.",
            "Rollback to the previous version prepared. It will take effect after the next reboot.",
        ),
    ] {
        let _lingua = LinguaDiProva::imposta(lingua);
        for (stato, atteso) in [
            (Ok(true), in_uso),
            (Ok(false), preparato),
            (Err("lettura fallita"), preparato),
        ] {
            let registro = Rc::new(RefCell::new(Vec::new()));
            let mut client = ClientFinto {
                registro: Some(Rc::clone(&registro)),
                ..Default::default()
            };
            let messaggio = esegui_torna_indietro(&mut client, || {
                registro.borrow_mut().push("leggi".into());
                stato.map_err(|errore| anyhow!(errore))
            })
            .unwrap();
            assert_eq!(messaggio, atteso, "{stato:?}");
            assert_eq!(
                *registro.borrow(),
                [
                    "iscrivi",
                    "torna_indietro",
                    "attendi:1:ritorno alla versione precedente",
                    "leggi"
                ]
            );
        }
    }
}

#[test]
fn non_legge_lo_stato_se_il_rollback_fallisce() {
    let operazione = "ritorno alla versione precedente";
    let messaggio = "Ritorno alla versione precedente non riuscito.";
    let mut client = ClientFinto {
        esito: Some(Ok(esito(1, operazione, false, messaggio))),
        ..Default::default()
    };
    let errore = esegui_torna_indietro(&mut client, || panic!("lettura imprevista"));
    assert_eq!(errore.unwrap_err().to_string(), messaggio);
    assert_eq!(
        client.chiamate,
        [
            "iscrivi",
            "torna_indietro",
            "attendi:1:ritorno alla versione precedente"
        ]
    );
}

#[test]
fn confronta_i_checksum_letti_prima_e_dopo_il_segnale() {
    for (lingua, preparato, gia_preparato, aggiornato) in [
        (
            Lingua::Italiano,
            "Aggiornamento preparato. Sarà attivo dal prossimo riavvio.",
            "Nessun aggiornamento nuovo. Le modifiche già preparate saranno attive dal prossimo riavvio.",
            "Il sistema è già aggiornato.",
        ),
        (
            Lingua::Inglese,
            "Update prepared. It will take effect after the next reboot.",
            "No new update. The changes already prepared will take effect after the next reboot.",
            "The system is already up to date.",
        ),
    ] {
        let _lingua = LinguaDiProva::imposta(lingua);
        for (prima, dopo, atteso) in [
            (Ok(Some("prima")), Ok(Some("dopo")), preparato),
            (Ok(Some("prima")), Ok(Some("prima")), gia_preparato),
            (Ok(None), Ok(None), aggiornato),
            (Ok(Some("prima")), Ok(None), aggiornato),
            (Ok(None), Ok(Some("dopo")), preparato),
            (Err("lettura fallita"), Ok(None), preparato),
            (Ok(None), Err("lettura fallita"), preparato),
        ] {
            let registro = Rc::new(RefCell::new(Vec::new()));
            let mut client = ClientFinto {
                registro: Some(Rc::clone(&registro)),
                ..Default::default()
            };
            let letture = RefCell::new([prima, dopo].into_iter());
            let messaggio = esegui_aggiorna(&mut client, || {
                registro.borrow_mut().push("leggi".into());
                letture
                    .borrow_mut()
                    .next()
                    .expect("lettura imprevista")
                    .map(|checksum| checksum.map(str::to_owned))
                    .map_err(|errore| anyhow!(errore))
            })
            .unwrap();
            assert_eq!(messaggio, atteso, "prima: {prima:?}, dopo: {dopo:?}");
            assert_eq!(
                *registro.borrow(),
                [
                    "leggi",
                    "iscrivi",
                    "aggiorna",
                    "attendi:1:aggiornamento",
                    "leggi"
                ]
            );
        }
    }
}

fn leggi_stato_contando(letture: &Cell<u32>) -> Result<Option<String>> {
    letture.set(letture.get() + 1);
    Ok(None)
}

#[test]
fn imposta_tutte_le_palette_e_varianti_di_avvio() {
    let _lingua = LinguaDiProva::imposta(Lingua::Italiano);
    for palette in ["tumas-it", "solarized", "tumas-net", "tumas-org"] {
        for (variante, variante_dbus) in [("light", "chiaro"), ("dark", "scuro")] {
            let mut client = ClientFinto {
                ultimo_id: 2,
                ..Default::default()
            };
            assert_eq!(
                esegui_tema_avvio(&mut client, palette, variante).unwrap(),
                "Tema di avvio impostato. Sarà attivo dal prossimo riavvio."
            );
            assert_eq!(
                client.chiamate,
                [
                    "iscrivi",
                    &format!("imposta_tema_avvio:{palette}:{variante_dbus}"),
                    "attendi:3:tema di avvio"
                ]
            );
        }
    }
}

#[test]
fn conferma_il_tema_di_avvio_in_inglese() {
    let _lingua = LinguaDiProva::imposta(Lingua::Inglese);
    let mut client = ClientFinto::default();
    assert_eq!(
        esegui_tema_avvio(&mut client, "tumas-it", "dark").unwrap(),
        "Boot theme set. It will take effect after the next reboot."
    );
    assert_eq!(
        client.chiamate,
        [
            "iscrivi",
            "imposta_tema_avvio:tumas-it:scuro",
            "attendi:1:tema di avvio"
        ]
    );
}

#[test]
fn rifiuta_argomenti_di_avvio_non_validi_prima_di_iscriversi() {
    let _lingua = LinguaDiProva::imposta(Lingua::Italiano);
    for (palette, variante, messaggio) in [
        ("sconosciuta", "dark", "Palette sconosciuta: sconosciuta"),
        ("tumas-it", "giallo", "Variante sconosciuta: giallo"),
        ("tumas-it", "auto", "Variante sconosciuta: auto"),
        ("tumas-it", "chiaro", "Variante sconosciuta: chiaro"),
        ("tumas-it", "scuro", "Variante sconosciuta: scuro"),
    ] {
        let mut client = ClientFinto::default();
        let errore = esegui_tema_avvio(&mut client, palette, variante).unwrap_err();
        assert_eq!(
            errore.to_string(),
            format!("{messaggio}\nUso: tumas theme boot PALETTE {{light,dark}}")
        );
        assert!(client.chiamate.is_empty());
    }
}

#[test]
fn traduce_gli_errori_del_metodo_senza_attendere_il_segnale() {
    for (nome, italiano, inglese) in [
        (
            "net.tumas.Tumasd1.Error.NonAutorizzato",
            "Autorizzazione negata: dettaglio",
            "Authorization denied: dettaglio",
        ),
        (
            "net.tumas.Tumasd1.Error.OperazioneInCorso",
            "Operazione già in corso: dettaglio",
            "Operation already in progress: dettaglio",
        ),
        (
            "net.tumas.Tumasd1.Error.ArgomentiNonValidi",
            "Argomenti non validi: dettaglio",
            "Invalid arguments: dettaglio",
        ),
        (
            "net.tumas.Tumasd1.Error.OperazioneFallita",
            "Errore di tumasd: dettaglio",
            "tumasd error: dettaglio",
        ),
        (
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "Impossibile contattare tumasd. Verifica che il servizio sia installato e attivo.",
            "Cannot contact tumasd. Check that the service is installed and running.",
        ),
        (
            "org.freedesktop.DBus.Error.NoReply",
            "Tempo scaduto in attesa di tumasd. Riprova.",
            "Timed out waiting for tumasd. Try again.",
        ),
    ] {
        let chiamata = zbus::Message::method_call(OGGETTO, "Aggiorna")
            .unwrap()
            .build(&())
            .unwrap();
        let risposta = zbus::Message::error(&chiamata.header(), nome)
            .unwrap()
            .build(&"dettaglio")
            .unwrap();
        for (lingua, atteso) in [(Lingua::Italiano, italiano), (Lingua::Inglese, inglese)] {
            let _lingua = LinguaDiProva::imposta(lingua);
            let mut client = ClientFinto {
                errore_metodo: Some(risposta.clone().into()),
                ..Default::default()
            };
            let letture = Cell::new(0);
            assert_eq!(
                esegui_aggiorna(&mut client, || leggi_stato_contando(&letture))
                    .unwrap_err()
                    .to_string(),
                atteso
            );
            assert_eq!(client.chiamate, ["iscrivi", "aggiorna"]);
            assert_eq!(letture.get(), 1);
        }
    }
}

#[test]
fn restituisce_il_messaggio_di_un_segnale_fallito() {
    for lingua in [Lingua::Italiano, Lingua::Inglese] {
        let _lingua = LinguaDiProva::imposta(lingua);
        verifica_messaggio_del_segnale_fallito();
    }
}

fn verifica_messaggio_del_segnale_fallito() {
    let messaggio =
        "Aggiornamento non riuscito. Dettagli nel registro di sistema: journalctl -u tumasd.";
    let mut client = ClientFinto {
        esito: Some(Ok(esito(1, "aggiornamento", false, messaggio))),
        ..Default::default()
    };
    let letture = Cell::new(0);
    assert_eq!(
        esegui_aggiorna(&mut client, || leggi_stato_contando(&letture))
            .unwrap_err()
            .to_string(),
        messaggio
    );
    assert_eq!(
        client.chiamate,
        ["iscrivi", "aggiorna", "attendi:1:aggiornamento"]
    );
    assert_eq!(letture.get(), 1);
}

#[test]
fn segnala_il_timeout_in_attesa_del_segnale() {
    for (lingua, atteso) in [
        (
            Lingua::Italiano,
            "Tempo scaduto in attesa di tumasd. Riprova.",
        ),
        (Lingua::Inglese, "Timed out waiting for tumasd. Try again."),
    ] {
        let _lingua = LinguaDiProva::imposta(lingua);
        let mut client = ClientFinto {
            esito: Some(Err(anyhow!(tempo_scaduto()))),
            ..Default::default()
        };
        let letture = Cell::new(0);
        assert_eq!(
            esegui_aggiorna(&mut client, || leggi_stato_contando(&letture))
                .unwrap_err()
                .to_string(),
            atteso
        );
        assert_eq!(
            client.chiamate,
            ["iscrivi", "aggiorna", "attendi:1:aggiornamento"]
        );
        assert_eq!(letture.get(), 1);
    }
}

#[test]
fn sceglie_solo_il_primo_esito_dell_operazione_attesa() {
    let estraneo = esito(1, "tema di avvio", true, "");
    let stesso_nome = esito(2, "aggiornamento", true, "");
    let primo = esito(3, "aggiornamento", false, "Primo esito");
    let secondo = esito(3, "aggiornamento", true, "Secondo esito");
    assert!(scegli_esito([Ok(esito(2, "aggiornamento", true, ""))], 3).is_none());
    assert_eq!(
        scegli_esito([Ok(estraneo), Ok(stesso_nome), Ok(primo), Ok(secondo)], 3)
            .unwrap()
            .unwrap(),
        esito(3, "aggiornamento", false, "Primo esito")
    );
}

#[test]
fn ignora_il_segnale_dbus_con_id_diverso_e_accetta_quello_atteso() {
    let eventi = [(4_u64, false, "Esito estraneo"), (5, true, "Esito atteso")].map(
        |(id, riuscita, messaggio)| {
            Message::signal(OGGETTO, NOME, "OperazioneFinita")
                .unwrap()
                .build(&(id, "aggiornamento", riuscita, messaggio))
                .unwrap()
        },
    );
    assert_eq!(
        scegli_esito(eventi.into_iter().map(EsitoOperazione::da_segnale), 5)
            .unwrap()
            .unwrap(),
        esito(5, "aggiornamento", true, "Esito atteso")
    );
}

#[test]
fn concede_almeno_dieci_minuti() {
    let durata = TEMPO_MASSIMO;
    assert!(durata >= Duration::from_secs(600));
    let durata_attesa_segnale = TEMPO_ATTESA_SEGNALE;
    assert!(durata_attesa_segnale >= Duration::from_secs(3000));
}

#[test]
fn installa_e_rimuove_le_librerie_attendendo_il_segnale() {
    for (lingua, installate, rimosse) in [
        (
            Lingua::Italiano,
            "Librerie pronte. Saranno disponibili dal prossimo riavvio.",
            "Librerie tolte. La modifica sarà attiva dal prossimo riavvio.",
        ),
        (
            Lingua::Inglese,
            "Libraries ready. They will be available after the next reboot.",
            "Libraries removed. The change will take effect after the next reboot.",
        ),
    ] {
        let _lingua = LinguaDiProva::imposta(lingua);
        let mut client = ClientFinto::default();
        let gruppi = ["windows", "compat", "windows"].map(String::from);
        assert_eq!(
            esegui_installa_librerie(&mut client, &gruppi).unwrap(),
            installate
        );
        assert_eq!(
            esegui_rimuovi_librerie(&mut client, &gruppi).unwrap(),
            rimosse
        );
        assert_eq!(
            client.chiamate,
            [
                "iscrivi",
                "installa_librerie:compat:windows",
                "attendi:1:installazione delle librerie",
                "iscrivi",
                "rimuovi_librerie:compat:windows",
                "attendi:2:rimozione delle librerie",
            ]
        );
    }
}

#[test]
fn consiglia_un_aggiornamento_solo_dopo_un_segnale_di_installazione_fallita() {
    for (lingua, consiglio) in [
        (
            Lingua::Italiano,
            "Se il problema continua, esegui «tumas update», riavvia il PC e riprova.",
        ),
        (
            Lingua::Inglese,
            r#"If the problem continues, run "tumas update", reboot the PC and try again."#,
        ),
    ] {
        let _lingua = LinguaDiProva::imposta(lingua);
        let gruppi = ["java".into()];
        let messaggio = "Dettagli nel registro di sistema: journalctl -u tumasd.";
        let mut client = ClientFinto {
            esito: Some(Ok(esito(
                1,
                "installazione delle librerie",
                false,
                messaggio,
            ))),
            ..Default::default()
        };
        assert_eq!(
            esegui_installa_librerie(&mut client, &gruppi)
                .unwrap_err()
                .to_string(),
            format!("{messaggio}\n{consiglio}")
        );
        client.esito = Some(Ok(esito(2, "rimozione delle librerie", false, messaggio)));
        assert_eq!(
            esegui_rimuovi_librerie(&mut client, &gruppi)
                .unwrap_err()
                .to_string(),
            messaggio
        );
    }
}

#[test]
fn gli_errori_del_metodo_non_aggiungono_il_consiglio() {
    let _lingua = LinguaDiProva::imposta(Lingua::Italiano);
    let chiamata = Message::method_call(OGGETTO, "InstallaLibrerie")
        .unwrap()
        .build(&(vec!["java"],))
        .unwrap();
    for (nome, atteso) in [
        (
            "net.tumas.Tumasd1.Error.NonAutorizzato",
            "Autorizzazione negata: dettaglio",
        ),
        (
            "net.tumas.Tumasd1.Error.OperazioneInCorso",
            "Operazione già in corso: dettaglio",
        ),
    ] {
        let risposta = Message::error(&chiamata.header(), nome)
            .unwrap()
            .build(&"dettaglio")
            .unwrap();
        let mut client = ClientFinto {
            errore_metodo: Some(risposta.into()),
            ..Default::default()
        };
        assert_eq!(
            esegui_installa_librerie(&mut client, &["java".into()])
                .unwrap_err()
                .to_string(),
            atteso
        );
        assert_eq!(client.chiamate, ["iscrivi", "installa_librerie:java"]);
    }
}

#[test]
fn traduce_il_rifiuto_dell_autorizzazione() {
    let chiamata = Message::method_call(OGGETTO, "InstallaLibrerie")
        .unwrap()
        .build(&(vec!["java"],))
        .unwrap();
    for (messaggio, italiano, inglese) in [
        (
            "Autorizzazione negata.",
            "Autorizzazione negata.",
            "Authorization denied.",
        ),
        (
            "Non è stato possibile verificare l'autorizzazione.",
            "Autorizzazione negata: Non è stato possibile verificare l'autorizzazione.",
            "Authorization denied: Non è stato possibile verificare l'autorizzazione.",
        ),
    ] {
        let risposta = Message::error(&chiamata.header(), "net.tumas.Tumasd1.Error.NonAutorizzato")
            .unwrap()
            .build(&messaggio)
            .unwrap();
        for (lingua, atteso) in [(Lingua::Italiano, italiano), (Lingua::Inglese, inglese)] {
            let _lingua = LinguaDiProva::imposta(lingua);
            let mut client = ClientFinto {
                errore_metodo: Some(risposta.clone().into()),
                ..Default::default()
            };
            assert_eq!(
                esegui_installa_librerie(&mut client, &["java".into()])
                    .unwrap_err()
                    .to_string(),
                atteso
            );
            assert_eq!(client.chiamate, ["iscrivi", "installa_librerie:java"]);
        }
    }
}

#[test]
fn la_validazione_dei_gruppi_precede_l_iscrizione() {
    let mut client = ClientFinto::default();
    for gruppi in [vec![], vec!["java".into(), "winetricks".into()]] {
        assert!(esegui_installa_librerie(&mut client, &gruppi).is_err());
        assert!(esegui_rimuovi_librerie(&mut client, &gruppi).is_err());
    }
    assert!(client.chiamate.is_empty());
}
