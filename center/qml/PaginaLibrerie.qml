import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ScrollablePage {
    id: pagina
    required property var comando
    property bool letturaRichiesta: false
    property bool elencoRichiesto: false
    property string operazione: ""
    property var codec: null
    property var gruppi: []
    title: qsTr("Librerie e codec")

    function statoGruppo(stato) {
        switch (stato) {
        case "installato": return qsTr("installato")
        case "pronto": return qsTr("pronto, serve un riavvio")
        case "tolto": return qsTr("tolto al prossimo riavvio")
        case "non-installato": return qsTr("non installato")
        case "parziale": return qsTr("installato in parte")
        default: return stato
        }
    }

    function chiediConferma(argomenti, azione, domanda) {
        conferma.argomenti = argomenti
        conferma.azione = azione
        conferma.domanda = domanda
        conferma.open()
    }

    function termina(messaggio, riuscita) {
        if (operazione === "status") {
            erroreCodec.text = messaggio
            elencoRichiesto = true
        } else if (operazione === "list") {
            erroreLibrerie.text = messaggio
        } else {
            esito.type = riuscita ? Kirigami.MessageType.Positive : Kirigami.MessageType.Error
            esito.text = messaggio
            letturaRichiesta = true
        }
        operazione = ""
    }

    // Rimanda ogni lettura al prossimo giro, dopo la consegna dell'esito precedente.
    Timer {
        interval: 0
        running: (pagina.letturaRichiesta || pagina.elencoRichiesto)
            && pagina.operazione === "" && !pagina.comando.occupato
        onTriggered: {
            const elenco = pagina.elencoRichiesto
            pagina.operazione = elenco ? "list" : "status"
            if (elenco)
                pagina.elencoRichiesto = false
            else
                pagina.letturaRichiesta = false
            pagina.comando.esegui(elenco ? ["libs", "list", "--json"] : ["codec", "status", "--json"],
                                  pagina.comando.timeoutBreve)
        }
    }

    Connections {
        target: pagina.comando
        enabled: pagina.operazione !== ""
        function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
            if (codiceUscita !== 0) {
                pagina.termina(erroriStandard.trim()
                    || qsTr("Operazione non riuscita (codice %1).").arg(codiceUscita), false)
                return
            }
            if (pagina.operazione === "modifica") {
                pagina.termina(uscitaStandard.replace(/\s+$/, ""), true)
                return
            }
            try {
                const dati = JSON.parse(uscitaStandard)
                if (pagina.operazione === "status") {
                    if (!dati || typeof dati !== "object" || Array.isArray(dati)
                            || typeof dati.stato !== "string" || typeof dati.attribuzione !== "string"
                            || (dati.versione != null && typeof dati.versione !== "string"))
                        throw new TypeError()
                    pagina.codec = dati
                } else {
                    if (!Array.isArray(dati) || !dati.every(gruppo => gruppo
                            && typeof gruppo.nome === "string" && typeof gruppo.descrizione === "string"
                            && typeof gruppo.stato === "string" && Array.isArray(gruppo.pacchetti)
                            && gruppo.pacchetti.every(pacchetto => typeof pacchetto === "string")
                            && (gruppo.dimensione_mb == null || typeof gruppo.dimensione_mb === "number")))
                        throw new TypeError()
                    pagina.gruppi = dati
                }
                pagina.termina("", true)
            } catch (errore) {
                pagina.termina(qsTr("Risposta di tumas non valida."), false)
            }
        }

        function onFallito(errore) {
            pagina.termina(errore, false)
        }
    }

    component Etichetta: Controls.Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }

    component Messaggio: Kirigami.InlineMessage {
        id: messaggio
        Layout.fillWidth: true
        type: Kirigami.MessageType.Error
        visible: text.length > 0
        implicitHeight: visible ? implicitContentHeight + topPadding + bottomPadding : 0
        contentItem: Etichetta { text: messaggio.text }
    }

    Kirigami.PromptDialog {
        id: conferma
        objectName: "confermaLibrerie"
        property var argomenti: []
        property string azione
        property string domanda
        title: qsTr("Conferma operazione")
        customFooterActions: [
            Kirigami.Action {
                text: conferma.azione
                enabled: !pagina.comando.occupato
                onTriggered: {
                    if (!conferma.opened || pagina.comando.occupato)
                        return
                    conferma.close()
                    esito.text = ""
                    pagina.operazione = "modifica"
                    pagina.comando.esegui(conferma.argomenti, pagina.comando.timeoutOperazione)
                }
            },
            Kirigami.Action {
                text: qsTr("Annulla")
                enabled: !pagina.comando.occupato
                onTriggered: conferma.close()
            }
        ]
        Etichetta { text: conferma.domanda }
        Etichetta {
            visible: conferma.argomenti[0] === "libs"
            text: qsTr("La modifica sarà attiva dopo il riavvio.")
        }
    }

    header: ColumnLayout {
        Messaggio {
            objectName: "operazioneInCorso"
            type: Kirigami.MessageType.Information
            visible: pagina.comando.operazioneInCorso
            text: qsTr("Operazione in corso. Può durare diversi minuti.")
        }
        Messaggio { id: esito; objectName: "esitoLibrerie" }
    }
    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing
        Controls.Button {
            objectName: "aggiornaLibrerie"
            text: qsTr("Aggiorna informazioni")
            enabled: !pagina.comando.occupato
            onClicked: pagina.letturaRichiesta = true
        }
        Kirigami.Heading { text: qsTr("Codec H.264"); level: 2 }
        Messaggio { id: erroreCodec; objectName: "erroreCodec" }
        ColumnLayout {
            id: sezioneCodec
            readonly property string stato: pagina.codec === null ? "" : pagina.codec.stato
            Layout.fillWidth: true
            visible: pagina.codec !== null
            Etichetta {
                objectName: "codecStato"
                text: {
                    switch (sezioneCodec.stato) {
                    case "attivo": return qsTr("attivo")
                    case "disattivato": return qsTr("disattivato")
                    case "da-scaricare": return qsTr("da scaricare")
                    default: return sezioneCodec.stato
                    }
                }
            }
            Etichetta {
                objectName: "codecVersione"
                text: pagina.codec?.versione ?? ""
                visible: text.length > 0
            }
            Etichetta {
                objectName: "codecAttribuzione"
                text: pagina.codec?.attribuzione ?? ""
            }
            Controls.Button {
                objectName: "codecCambia"
                visible: ["attivo", "disattivato", "da-scaricare"].includes(sezioneCodec.stato)
                enabled: !pagina.comando.occupato
                text: sezioneCodec.stato === "attivo" ? qsTr("Disattiva")
                    : sezioneCodec.stato === "da-scaricare" ? qsTr("Scarica e attiva") : qsTr("Attiva")
                Accessible.name: qsTr("%1 il codec H.264").arg(text)
                onClicked: {
                    const attivo = sezioneCodec.stato === "attivo"
                    const domanda = attivo ? qsTr("Disattivare il codec H.264?")
                        : sezioneCodec.stato === "da-scaricare" ? qsTr("Scaricare e attivare il codec H.264?")
                        : qsTr("Attivare il codec H.264?")
                    pagina.chiediConferma(["codec", attivo ? "disable" : "enable"], text, domanda)
                }
            }
        }
        Kirigami.Heading { text: qsTr("Librerie aggiuntive"); level: 2 }
        Messaggio { id: erroreLibrerie; objectName: "erroreLibrerie" }
        Etichetta {
            objectName: "serveRiavvio"
            visible: pagina.gruppi.some(gruppo => gruppo.stato === "pronto" || gruppo.stato === "tolto")
            text: qsTr("Alcune modifiche saranno attive dopo il riavvio.")
        }
        Repeater {
            model: pagina.gruppi
            ColumnLayout {
                id: riga
                required property var modelData
                Layout.fillWidth: true
                objectName: "gruppo-" + modelData.nome
                Etichetta { text: riga.modelData.descrizione; font.bold: true }
                Etichetta { text: riga.modelData.nome }
                Etichetta {
                    visible: riga.modelData.dimensione_mb != null
                    text: visible ? qsTr("circa %1 MB").arg(riga.modelData.dimensione_mb) : ""
                }
                Etichetta { text: riga.modelData.pacchetti.join(", ") }
                Etichetta {
                    objectName: "gruppoStato-" + riga.modelData.nome
                    text: pagina.statoGruppo(riga.modelData.stato)
                }
                RowLayout {
                    Controls.Button {
                        objectName: "gruppoInstalla-" + riga.modelData.nome
                        visible: ["non-installato", "tolto", "parziale"].includes(riga.modelData.stato)
                        enabled: !pagina.comando.occupato
                        text: qsTr("Installa")
                        Accessible.name: qsTr("Installa %1").arg(riga.modelData.descrizione || riga.modelData.nome)
                        onClicked: pagina.chiediConferma(["libs", "install", riga.modelData.nome], text,
                                                         qsTr("Installare il gruppo %1?").arg(riga.modelData.nome))
                    }
                    Controls.Button {
                        objectName: "gruppoRimuovi-" + riga.modelData.nome
                        visible: ["installato", "pronto", "parziale"].includes(riga.modelData.stato)
                        enabled: !pagina.comando.occupato
                        text: qsTr("Rimuovi")
                        Accessible.name: qsTr("Rimuovi %1").arg(riga.modelData.descrizione || riga.modelData.nome)
                        onClicked: pagina.chiediConferma(["libs", "remove", riga.modelData.nome], text,
                                                         qsTr("Rimuovere il gruppo %1?").arg(riga.modelData.nome))
                    }
                }
            }
        }
    }
}
