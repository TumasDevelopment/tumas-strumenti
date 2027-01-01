import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ScrollablePage {
    id: pagina

    required property var comando
    required property var stato
    property bool letturaRichiesta: false
    property bool datiDisponibili: false
    property string operazione: ""
    readonly property bool puoTornare: datiDisponibili && stato.rollback && !letturaRichiesta

    title: qsTr("Aggiornamenti")

    function chiediConferma(azione) {
        conferma.azione = azione
        conferma.open()
    }

    Timer {
        interval: 0
        running: pagina.letturaRichiesta && !pagina.comando.occupato
        onTriggered: {
            pagina.letturaRichiesta = false
            pagina.datiDisponibili = false
            messaggioStato.text = ""
            pagina.operazione = "status"
            pagina.comando.esegui(["status", "--json"], pagina.comando.timeoutBreve)
        }
    }

    Connections {
        target: pagina.comando
        enabled: pagina.operazione !== ""

        function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
            const azione = pagina.operazione
            pagina.operazione = ""
            if (codiceUscita !== 0) {
                mostraErrore(azione, erroriStandard.trim()
                    || qsTr("Operazione non riuscita (codice %1).").arg(codiceUscita))
            } else if (azione === "status") {
                pagina.datiDisponibili = pagina.stato.aggiorna(uscitaStandard)
                if (!pagina.datiDisponibili)
                    mostraErrore(azione, pagina.stato.errore)
            } else {
                messaggio.type = Kirigami.MessageType.Positive
                messaggio.text = azione === "update"
                    ? (uscitaStandard.trim()
                        || qsTr("Aggiornamento preparato. L'effetto si vede dal prossimo riavvio."))
                    : (uscitaStandard.trim()
                        || qsTr("Ritorno alla versione precedente preparato. L'effetto si vede dal prossimo riavvio."))
                pagina.letturaRichiesta = true
            }
        }

        function onFallito(errore) {
            mostraErrore(pagina.operazione, errore)
            pagina.operazione = ""
        }

        function mostraErrore(azione, errore) {
            const destinazione = azione === "status" ? messaggioStato : messaggio
            destinazione.type = Kirigami.MessageType.Error
            destinazione.text = errore
        }
    }

    Kirigami.PromptDialog {
        id: conferma
        property string azione
        readonly property bool aggiorna: azione === "update"
        title: aggiorna ? qsTr("Aggiornare il sistema?") : qsTr("Tornare alla versione precedente?")
        subtitle: qsTr("L'effetto si vede dal prossimo riavvio.")
        customFooterActions: [
            Kirigami.Action {
                text: conferma.aggiorna ? qsTr("Aggiorna") : qsTr("Torna indietro")
                enabled: !pagina.comando.occupato && (conferma.aggiorna || pagina.puoTornare)
                onTriggered: {
                    conferma.close()
                    messaggio.text = ""
                    pagina.operazione = conferma.azione
                    pagina.comando.esegui([conferma.azione], pagina.comando.timeoutOperazione)
                }
            },
            Kirigami.Action {
                text: qsTr("Annulla")
                onTriggered: conferma.close()
            }
        ]
    }

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Kirigami.InlineMessage {
            objectName: "operazioneInCorso"
            Layout.fillWidth: true
            type: Kirigami.MessageType.Information
            visible: pagina.comando.operazioneInCorso
            text: qsTr("Operazione in corso. Può durare diversi minuti.")
        }

        Kirigami.InlineMessage {
            id: messaggioStato
            Layout.fillWidth: true
            visible: text.length > 0
        }

        Kirigami.InlineMessage {
            id: messaggio
            Layout.fillWidth: true
            visible: text.length > 0
        }

        Controls.Label {
            Layout.fillWidth: true
            visible: pagina.datiDisponibili
            text: qsTr("Versione installata: %1").arg(pagina.stato.versione)
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }

        Controls.Label {
            visible: pagina.datiDisponibili
            text: pagina.stato.rollback ? qsTr("Versione precedente disponibile")
                : qsTr("Nessuna versione precedente")
        }

        Controls.Button {
            text: qsTr("Aggiorna il sistema")
            enabled: !pagina.comando.occupato
            onClicked: pagina.chiediConferma("update")
        }

        Controls.Button {
            text: qsTr("Torna alla versione precedente")
            enabled: pagina.puoTornare && !pagina.comando.occupato
            onClicked: pagina.chiediConferma("rollback")
        }
    }
}
