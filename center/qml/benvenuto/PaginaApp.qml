import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ScrollablePage {
    id: pagina

    required property var comando
    required property var consigliate
    required property var coda
    property var idsScelti: []

    signal indietroRichiesto()
    signal proseguiRichiesto()

    title: qsTr("App consigliate")
    Component.onCompleted: consigliate.carica(":/benvenuto/app-consigliate.json")

    function installaCorrente() {
        comando.esegui(coda.argomentiCorrenti(), comando.timeoutOperazione)
    }

    Connections {
        target: pagina.comando
        enabled: pagina.coda.inCorso

        function onFinito(codice, uscita, errori) {
            pagina.coda.segnaEsito(codice, errori)
            if (pagina.coda.inCorso)
                pagina.installaCorrente()
        }

        function onFallito(errore) {
            pagina.coda.segnaEsito(-1, errore)
            // Attende che QProcess termini la gestione dell'avvio fallito.
            if (pagina.coda.inCorso)
                Qt.callLater(pagina.installaCorrente)
        }
    }

    header: Kirigami.InlineMessage {
        position: Kirigami.InlineMessage.Position.Header
        visible: text.length > 0
        type: pagina.consigliate.errore ? Kirigami.MessageType.Error : Kirigami.MessageType.Information
        text: pagina.consigliate.errore || (pagina.coda.inCorso
            ? qsTr("Installazione %1 di %2: %3").arg(pagina.coda.indice).arg(pagina.coda.totale)
                .arg(pagina.coda.idCorrente)
            : pagina.coda.completata ? qsTr("Installazioni completate.") : "")
    }

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Repeater {
            model: pagina.consigliate.elenco

            ColumnLayout {
                id: riga
                required property var modelData
                Layout.fillWidth: true
                spacing: 0

                Controls.CheckBox {
                    text: riga.modelData.nome
                    font.bold: true
                    enabled: !pagina.coda.inCorso
                    checked: pagina.idsScelti.includes(riga.modelData.id)
                    onToggled: pagina.idsScelti = checked
                        ? pagina.idsScelti.concat(riga.modelData.id)
                        : pagina.idsScelti.filter(id => id !== riga.modelData.id)
                }
                Controls.Label {
                    Layout.fillWidth: true
                    text: riga.modelData.descrizione
                    wrapMode: Text.Wrap
                }
                Controls.Label {
                    Layout.fillWidth: true
                    text: riga.modelData.id
                    color: Kirigami.Theme.disabledTextColor
                    wrapMode: Text.Wrap
                }
            }
        }

        Controls.Button {
            text: qsTr("Installa le app scelte")
            enabled: pagina.idsScelti.length > 0 && !pagina.comando.occupato && !pagina.coda.inCorso
            onClicked: {
                pagina.coda.imposta(pagina.idsScelti)
                pagina.installaCorrente()
            }
        }

        Repeater {
            model: pagina.coda.esiti

            Controls.Label {
                required property var modelData
                Layout.fillWidth: true
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                text: modelData.riuscita ? qsTr("%1: installata").arg(modelData.id)
                    : qsTr("%1: errore: %2").arg(modelData.id).arg(modelData.messaggio)
            }
        }
    }

    footer: Controls.ToolBar {
        enabled: !pagina.coda.inCorso
        contentItem: RowLayout {
            Controls.Button {
                text: qsTr("Indietro")
                onClicked: pagina.indietroRichiesto()
            }
            Item { Layout.fillWidth: true }

            Controls.Button {
                text: qsTr("Salta")
                onClicked: pagina.proseguiRichiesto()
            }
            Controls.Button {
                text: qsTr("Avanti")
                onClicked: pagina.proseguiRichiesto()
            }
        }
    }
}
