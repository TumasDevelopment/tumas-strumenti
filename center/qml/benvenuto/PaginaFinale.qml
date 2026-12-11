import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Tumas.Benvenuto 1.0

Kirigami.ScrollablePage {
    id: pagina

    required property var stato
    required property var coda
    required property string paletteApplicata
    readonly property int installate: coda.esiti.filter(esito => esito.riuscita).length

    signal indietroRichiesto()

    title: qsTr("Tutto pronto")

    ElencoPalette { id: elencoPalette }

    header: Kirigami.InlineMessage {
        id: messaggio
        position: Kirigami.InlineMessage.Position.Header
        type: Kirigami.MessageType.Error
        visible: text.length > 0
    }

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Controls.Label {
            Layout.fillWidth: true
            visible: text.length > 0
            text: pagina.paletteApplicata
                ? qsTr("Palette applicata: %1").arg(elencoPalette.nomeLeggibile(pagina.paletteApplicata))
                : pagina.coda.esiti.length === 0 ? qsTr("La procedura è completa.") : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
        Controls.Label {
            Layout.fillWidth: true
            visible: pagina.coda.esiti.length > 0
            text: qsTr("Applicazioni installate: %1. Applicazioni non installate: %2.")
                .arg(pagina.installate).arg(pagina.coda.esiti.length - pagina.installate)
            wrapMode: Text.Wrap
        }
        Controls.Button {
            text: qsTr("Apri Tumas Center")
            onClicked: messaggio.text = pagina.stato.apriCenter() ? "" : qsTr("Impossibile avviare Tumas Center.")
        }
    }

    footer: Controls.ToolBar {
        contentItem: RowLayout {
            Controls.Button {
                text: qsTr("Indietro")
                onClicked: pagina.indietroRichiesto()
            }
            Item { Layout.fillWidth: true }

            Controls.Button {
                text: qsTr("Inizia")
                onClicked: {
                    if (pagina.stato.segnaFatta())
                        Qt.quit()
                    else
                        messaggio.text = qsTr("Impossibile salvare lo stato della procedura.")
                }
            }
        }
    }
}
