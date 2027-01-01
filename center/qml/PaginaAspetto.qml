import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Tumas.Center 1.0

Kirigami.ScrollablePage {
    id: pagina

    required property var comando
    property bool letturaRichiesta: false
    property string operazione: ""
    property int indicePalette: -1
    readonly property string paletteScelta: elencoPalette.nomi[indicePalette] ?? ""
    readonly property bool puoApplicare: paletteScelta !== "" && !comando.occupato
    readonly property bool puoApplicareAvvio: puoApplicare
        && ["tumas-it", "solarized", "tumas-net", "tumas-org"].includes(paletteScelta)

    title: qsTr("Aspetto")

    ElencoPalette { id: elencoPalette }

    function esegui(azione, variante) {
        if (azione === "boot" && !puoApplicareAvvio)
            return

        messaggio.text = ""
        operazione = azione
        if (azione === "list") {
            comando.esegui(["theme", "list"], comando.timeoutBreve)
        } else if (azione === "boot") {
            comando.esegui(["theme", "boot", paletteScelta, variante], comando.timeoutOperazione)
        } else {
            comando.esegui(["theme", "set", paletteScelta, variante], comando.timeoutBreve)
        }
    }

    // Il comando si libera prima di emettere l'esito.
    Timer {
        interval: 0
        running: pagina.letturaRichiesta && !pagina.comando.occupato
        onTriggered: {
            pagina.letturaRichiesta = false
            pagina.esegui("list")
        }
    }

    Connections {
        target: pagina.comando
        enabled: pagina.operazione !== ""

        function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
            const azione = pagina.operazione
            pagina.operazione = ""
            messaggio.type = Kirigami.MessageType.Error
            if (codiceUscita !== 0) {
                messaggio.text = erroriStandard.trim()
                    || qsTr("Operazione non riuscita (codice %1).").arg(codiceUscita)
            } else if (azione === "list") {
                const selezione = pagina.paletteScelta
                if (!elencoPalette.leggi(uscitaStandard))
                    messaggio.text = elencoPalette.errore
                else if (pagina.paletteScelta !== selezione)
                    pagina.indicePalette = elencoPalette.nomi.indexOf(selezione)
            } else {
                messaggio.type = Kirigami.MessageType.Positive
                messaggio.text = azione === "set" ? qsTr("Tema applicato.")
                    : qsTr("Tema di avvio impostato. Vale dal riavvio.")
            }
        }

        function onFallito(errore) {
            pagina.operazione = ""
            messaggio.type = Kirigami.MessageType.Error
            messaggio.text = errore
        }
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

        Repeater {
            model: elencoPalette.nomi
            Controls.RadioButton {
                required property string modelData
                required property int index
                objectName: "palette-" + modelData
                text: elencoPalette.nomeLeggibile(modelData)
                checked: pagina.indicePalette === index
                onClicked: pagina.indicePalette = index
            }
        }

        RowLayout {
            Controls.Button {
                objectName: "desktopChiaro"
                text: qsTr("Chiaro")
                Accessible.name: qsTr("%1 per il desktop").arg(text)
                enabled: pagina.puoApplicare
                onClicked: pagina.esegui("set", "light")
            }
            Controls.Button {
                objectName: "desktopScuro"
                text: qsTr("Scuro")
                Accessible.name: qsTr("%1 per il desktop").arg(text)
                enabled: pagina.puoApplicare
                onClicked: pagina.esegui("set", "dark")
            }
            Controls.Button {
                objectName: "desktopAutomatico"
                text: qsTr("Automatico")
                Accessible.name: qsTr("%1 per il desktop").arg(text)
                enabled: pagina.puoApplicare
                onClicked: pagina.esegui("set", "auto")
            }
        }

        Kirigami.Heading { text: qsTr("Avvio e accesso"); level: 2 }

        Controls.Label {
            Layout.fillWidth: true
            text: qsTr("Chiede la password di amministratore. Vale dal riavvio.")
            wrapMode: Text.Wrap
        }

        RowLayout {
            Controls.Button {
                objectName: "avvioChiaro"
                text: qsTr("Chiaro")
                Accessible.name: qsTr("%1 per l'avvio e l'accesso").arg(text)
                enabled: pagina.puoApplicareAvvio
                onClicked: pagina.esegui("boot", "light")
            }
            Controls.Button {
                objectName: "avvioScuro"
                text: qsTr("Scuro")
                Accessible.name: qsTr("%1 per l'avvio e l'accesso").arg(text)
                enabled: pagina.puoApplicareAvvio
                onClicked: pagina.esegui("boot", "dark")
            }
        }
    }
}
