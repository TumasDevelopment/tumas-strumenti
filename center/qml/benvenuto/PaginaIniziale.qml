import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ScrollablePage {
    id: pagina

    signal avantiRichiesto()

    title: qsTr("Benvenuto in Tumas OS")

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Controls.Label {
            Layout.fillWidth: true
            text: qsTr("Sceglierai l'aspetto di Tumas OS e potrai installare le app consigliate.")
            wrapMode: Text.Wrap
        }

        Controls.Label {
            Layout.fillWidth: true
            text: qsTr("Alla fine potrai aprire Tumas Center.")
            wrapMode: Text.Wrap
        }
    }

    footer: Controls.ToolBar {
        contentItem: RowLayout {
            Item { Layout.fillWidth: true }

            Controls.Button {
                text: qsTr("Avanti")
                onClicked: pagina.avantiRichiesto()
            }
        }
    }
}
