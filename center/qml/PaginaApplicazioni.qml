import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Tumas.Center 1.0

Kirigami.ScrollablePage {
    id: pagina

    required property var comando
    property bool letturaRichiesta: false
    property bool elencoLetto: false
    property string operazione: ""
    readonly property bool puoModificare: campoId.text.trim().length > 0 && !comando.occupato

    title: qsTr("Applicazioni")

    ElencoApplicazioni { id: applicazioni }

    function esegui(argomenti, timeout) {
        operazione = argomenti[0]
        comando.esegui(argomenti, timeout)
    }

    function chiediConferma(azione, idApplicazione) {
        conferma.azione = azione
        conferma.idApplicazione = idApplicazione
        conferma.open()
    }

    // Attende la consegna dell'esito prima di riutilizzare il comando condiviso.
    Timer {
        interval: 0
        running: pagina.letturaRichiesta && !pagina.comando.occupato
        onTriggered: {
            pagina.letturaRichiesta = false
            messaggioElenco.text = ""
            pagina.esegui(["list"], pagina.comando.timeoutBreve)
        }
    }

    Connections {
        target: pagina.comando
        enabled: pagina.operazione !== ""

        function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
            const azione = pagina.operazione
            pagina.operazione = ""
            if (codiceUscita !== 0) {
                mostraErrore(azione, erroriStandard
                    || qsTr("Operazione non riuscita (codice %1).").arg(codiceUscita))
            } else if (azione === "list") {
                if (applicazioni.leggi(uscitaStandard))
                    pagina.elencoLetto = true
                else
                    mostraErrore(azione, applicazioni.errore)
            } else if (azione === "search") {
                risultato.text = uscitaStandard || qsTr("Nessun risultato.")
            } else {
                messaggio.type = Kirigami.MessageType.Positive
                messaggio.text = azione === "install" ? qsTr("Installazione completata.")
                    : qsTr("Rimozione completata.")
                pagina.letturaRichiesta = true
            }
        }

        function onFallito(errore) {
            mostraErrore(pagina.operazione, errore)
            pagina.operazione = ""
        }

        function mostraErrore(azione, errore) {
            const destinazione = azione === "list" ? messaggioElenco : messaggio
            destinazione.type = Kirigami.MessageType.Error
            destinazione.text = errore
        }
    }

    Kirigami.PromptDialog {
        id: conferma
        property string azione
        property string idApplicazione
        readonly property bool installa: azione === "install"
        title: installa ? qsTr("Installare %1?").arg(idApplicazione)
            : qsTr("Rimuovere %1?").arg(idApplicazione)
        subtitle: installa
            ? qsTr("L'applicazione viene installata da Flathub come applicazione di sistema. L'eventuale password la chiede polkit.")
            : qsTr("L'applicazione viene rimossa dal sistema.")
        customFooterActions: [
            Kirigami.Action {
                text: conferma.installa ? qsTr("Installa") : qsTr("Rimuovi")
                enabled: !pagina.comando.occupato
                onTriggered: {
                    conferma.close()
                    messaggio.text = ""
                    pagina.esegui([conferma.azione, conferma.idApplicazione, "--yes"],
                                  pagina.comando.timeoutOperazione)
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
            id: messaggio
            Layout.fillWidth: true
            visible: text.length > 0
        }

        RowLayout {
            Layout.fillWidth: true

            Controls.TextField {
                id: campoRicerca
                objectName: "campoRicerca"
                Layout.fillWidth: true
                placeholderText: qsTr("Cerca su Flathub")
                Accessible.name: campoRicerca.placeholderText
            }

            Controls.Button {
                text: qsTr("Cerca")
                enabled: campoRicerca.text.trim().length > 0 && !pagina.comando.occupato
                onClicked: {
                    messaggio.text = ""
                    risultato.text = ""
                    pagina.esegui(["search", campoRicerca.text], pagina.comando.timeoutLungo)
                }
            }
        }

        Controls.ScrollView {
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            Layout.preferredHeight: 8 * Kirigami.Units.gridUnit
            visible: risultato.text.length > 0
            clip: true

            Controls.TextArea {
                id: risultato
                objectName: "risultato"
                Accessible.name: qsTr("Risultati della ricerca")
                readOnly: true
                textFormat: TextEdit.PlainText
                font: Kirigami.Theme.fixedWidthFont
            }
        }

        RowLayout {
            Layout.fillWidth: true

            Controls.TextField {
                id: campoId
                objectName: "campoId"
                Layout.fillWidth: true
                placeholderText: qsTr("ID dell'applicazione")
                Accessible.name: campoId.placeholderText
            }

            Controls.Button {
                objectName: "installaDaId"
                text: qsTr("Installa")
                Accessible.name: qsTr("Installa l'applicazione con l'ID indicato")
                enabled: pagina.puoModificare
                onClicked: pagina.chiediConferma("install", campoId.text)
            }

            Controls.Button {
                objectName: "rimuoviDaId"
                text: qsTr("Rimuovi")
                Accessible.name: qsTr("Rimuovi l'applicazione con l'ID indicato")
                enabled: pagina.puoModificare
                onClicked: pagina.chiediConferma("remove", campoId.text)
            }
        }

        Kirigami.Heading { text: qsTr("Applicazioni installate"); level: 2 }

        Kirigami.InlineMessage {
            id: messaggioElenco
            Layout.fillWidth: true
            visible: text.length > 0
        }

        Controls.Label {
            visible: pagina.elencoLetto && applicazioni.applicazioni.length === 0
            text: qsTr("Nessuna applicazione installata.")
        }

        Repeater {
            model: applicazioni.applicazioni

            RowLayout {
                id: riga
                required property var modelData
                Layout.fillWidth: true

                ColumnLayout {
                    Layout.fillWidth: true

                    Controls.Label {
                        Layout.fillWidth: true
                        text: riga.modelData.nome
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.bold: true
                    }
                    Controls.Label {
                        Layout.fillWidth: true
                        text: riga.modelData.id
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                    }
                    Controls.Label {
                        Layout.fillWidth: true
                        text: qsTr("Versione: %1 · Origine: %2")
                            .arg(riga.modelData.versione).arg(riga.modelData.origine)
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                    }
                }

                Controls.Button {
                    objectName: "rimuovi-" + riga.modelData.id
                    text: qsTr("Rimuovi")
                    Accessible.name: qsTr("Rimuovi %1").arg(riga.modelData.nome.trim() || riga.modelData.id)
                    enabled: riga.modelData.id.trim().length > 0 && !pagina.comando.occupato
                    onClicked: pagina.chiediConferma("remove", riga.modelData.id)
                }
            }
        }
    }
}
