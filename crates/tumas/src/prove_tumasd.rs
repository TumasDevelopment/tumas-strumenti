use super::*;
use crate::theme::esegui_tema_avvio;

#[derive(Default)]
struct ClientFinto {
    chiamate: Vec<String>,
    errore_metodo: Option<Error>,
    esito: Option<Result<EsitoOperazione>>,
}

impl ClientFinto {
    fn registra_metodo(&mut self, chiamata: String) -> Result<()> {
        self.chiamate.push(chiamata);
        match self.errore_metodo.take() {
            Some(errore) => Err(traduci_errore(errore)),
            None => Ok(()),
        }
    }
}

impl ClientTumasd for ClientFinto {
    fn iscrivi_operazione_finita(&mut self) -> Result<()> {
        self.chiamate.push("iscrivi".into());
        Ok(())
    }

    fn aggiorna(&mut self) -> Result<()> {
        self.registra_metodo("aggiorna".into())
    }

    fn torna_indietro(&mut self) -> Result<()> {
        self.registra_metodo("torna_indietro".into())
    }

    fn imposta_tema_avvio(&mut self, palette: &str, variante: &str) -> Result<()> {
        self.registra_metodo(format!("imposta_tema_avvio:{palette}:{variante}"))
    }

    fn attendi_operazione_finita(&mut self, operazione: &str) -> Result<EsitoOperazione> {
        self.chiamate.push(format!("attendi:{operazione}"));
        self.esito
            .take()
            .unwrap_or_else(|| Ok(esito(operazione, true, "")))
    }
}

fn esito(operazione: &str, riuscita: bool, messaggio: &str) -> EsitoOperazione {
    EsitoOperazione {
        operazione: operazione.into(),
        riuscita,
        messaggio: messaggio.into(),
    }
}

#[test]
fn aggiorna_e_attende_il_segnale() {
    let mut client = ClientFinto::default();
    assert_eq!(
        esegui_aggiorna(&mut client).unwrap(),
        "Aggiornamento preparato. Sarà attivo dal prossimo riavvio."
    );
    assert_eq!(
        client.chiamate,
        ["iscrivi", "aggiorna", "attendi:aggiornamento"]
    );
}

#[test]
fn torna_indietro_e_attende_il_segnale() {
    let mut client = ClientFinto::default();
    assert_eq!(
        esegui_torna_indietro(&mut client).unwrap(),
        "Ritorno alla versione precedente preparato. Sarà attivo dal prossimo riavvio."
    );
    assert_eq!(
        client.chiamate,
        [
            "iscrivi",
            "torna_indietro",
            "attendi:ritorno alla versione precedente"
        ]
    );
}

#[test]
fn imposta_tutte_le_palette_e_varianti_di_avvio() {
    for palette in ["tumas-it", "solarized", "tumas-net", "tumas-org"] {
        for variante in ["chiaro", "scuro"] {
            let mut client = ClientFinto::default();
            assert_eq!(
                esegui_tema_avvio(&mut client, palette, variante).unwrap(),
                "Tema di avvio impostato. Sarà attivo dal prossimo riavvio."
            );
            assert_eq!(
                client.chiamate,
                [
                    "iscrivi",
                    &format!("imposta_tema_avvio:{palette}:{variante}"),
                    "attendi:tema di avvio"
                ]
            );
        }
    }
}

#[test]
fn rifiuta_argomenti_di_avvio_non_validi_prima_di_iscriversi() {
    for (palette, variante, messaggio) in [
        ("sconosciuta", "scuro", "Palette sconosciuta: sconosciuta"),
        ("tumas-it", "giallo", "Variante sconosciuta: giallo"),
        ("tumas-it", "auto", "Variante sconosciuta: auto"),
    ] {
        let mut client = ClientFinto::default();
        let errore = esegui_tema_avvio(&mut client, palette, variante).unwrap_err();
        assert_eq!(
            errore.to_string(),
            format!("{messaggio}\nUso: tumas theme avvio PALETTE {{chiaro,scuro}}")
        );
        assert!(client.chiamate.is_empty());
    }
}

#[test]
fn traduce_gli_errori_del_metodo_senza_attendere_il_segnale() {
    for (nome, atteso) in [
        (
            "net.tumas.Tumasd1.Error.NonAutorizzato",
            "Autorizzazione negata: dettaglio",
        ),
        (
            "net.tumas.Tumasd1.Error.OperazioneInCorso",
            "Operazione già in corso: dettaglio",
        ),
        (
            "net.tumas.Tumasd1.Error.ArgomentiNonValidi",
            "Argomenti non validi: dettaglio",
        ),
        (
            "net.tumas.Tumasd1.Error.OperazioneFallita",
            "Errore di tumasd: dettaglio",
        ),
        (
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "Impossibile contattare tumasd. Verifica che il servizio sia installato e attivo.",
        ),
        (
            "org.freedesktop.DBus.Error.NoReply",
            "Tempo scaduto in attesa di tumasd. Riprova.",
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
        let mut client = ClientFinto {
            errore_metodo: Some(risposta.into()),
            ..Default::default()
        };
        assert_eq!(
            esegui_aggiorna(&mut client).unwrap_err().to_string(),
            atteso
        );
        assert_eq!(client.chiamate, ["iscrivi", "aggiorna"]);
    }
}

#[test]
fn restituisce_il_messaggio_di_un_segnale_fallito() {
    let mut client = ClientFinto {
        esito: Some(Ok(esito("aggiornamento", false, "Aggiornamento fallito."))),
        ..Default::default()
    };
    assert_eq!(
        esegui_aggiorna(&mut client).unwrap_err().to_string(),
        "Aggiornamento fallito."
    );
    assert_eq!(
        client.chiamate,
        ["iscrivi", "aggiorna", "attendi:aggiornamento"]
    );
}

#[test]
fn segnala_il_timeout_in_attesa_del_segnale() {
    let mut client = ClientFinto {
        esito: Some(Err(anyhow!(TEMPO_SCADUTO))),
        ..Default::default()
    };
    assert_eq!(
        esegui_aggiorna(&mut client).unwrap_err().to_string(),
        "Tempo scaduto in attesa di tumasd. Riprova."
    );
    assert_eq!(
        client.chiamate,
        ["iscrivi", "aggiorna", "attendi:aggiornamento"]
    );
}

#[test]
fn sceglie_solo_il_primo_esito_dell_operazione_attesa() {
    let estraneo = esito("tema di avvio", true, "");
    let primo = esito("aggiornamento", false, "Primo esito");
    let secondo = esito("aggiornamento", true, "Secondo esito");
    assert!(scegli_esito([Ok(esito("tema di avvio", true, ""))], "aggiornamento").is_none());
    assert_eq!(
        scegli_esito([Ok(estraneo), Ok(primo), Ok(secondo)], "aggiornamento")
            .unwrap()
            .unwrap(),
        esito("aggiornamento", false, "Primo esito")
    );
}

#[test]
fn concede_almeno_dieci_minuti() {
    let durata = TEMPO_MASSIMO;
    assert!(durata >= Duration::from_secs(600));
}
