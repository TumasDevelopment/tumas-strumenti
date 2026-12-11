import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Tumas.Benvenuto 1.0

Kirigami.ScrollablePage {
    id: pagina

    required property ComandoTumas comando
    property bool letturaRichiesta: false
    property string operazione: ""
    property int indicePalette: -1
    property string variante: "auto"
    readonly property string paletteScelta: elencoPalette.nomi[indicePalette] ?? ""
    readonly property bool puoApplicare: paletteScelta !== "" && !comando.occupato && !letturaRichiesta

    signal indietroRichiesto()
    signal proseguiRichiesto()

    title: qsTr("Aspetto")

    ElencoPalette { id: elencoPalette }

    function esegui(azione) {
        messaggio.text = ""
        operazione = azione
        if (azione === "elenco") {
            comando.esegui(["theme", "elenco"], comando.timeoutBreve)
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
            pagina.esegui("elenco")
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
            } else if (azione === "elenco") {
                const selezione = pagina.paletteScelta
                if (!elencoPalette.leggi(uscitaStandard))
                    messaggio.text = elencoPalette.errore
                else if (pagina.paletteScelta !== selezione)
                    pagina.indicePalette = elencoPalette.nomi.indexOf(selezione)
            } else {
                messaggio.type = Kirigami.MessageType.Positive
                messaggio.text = qsTr("Tema applicato.")
            }
        }

        function onFallito(errore) {
            pagina.operazione = ""
            messaggio.type = Kirigami.MessageType.Error
            messaggio.text = errore
        }
    }

    header: Kirigami.InlineMessage {
        id: messaggio
        position: Kirigami.InlineMessage.Position.Header
        visible: text.length > 0
    }

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Repeater {
            model: elencoPalette.nomi
            Controls.RadioButton {
                required property string modelData
                required property int index
                text: elencoPalette.nomeLeggibile(modelData)
                checked: pagina.indicePalette === index
                onClicked: pagina.indicePalette = index
            }
        }

        RowLayout {
            Controls.Button {
                text: qsTr("Chiaro")
                checkable: true
                autoExclusive: true
                checked: pagina.variante === "chiaro"
                onClicked: pagina.variante = "chiaro"
            }
            Controls.Button {
                text: qsTr("Scuro")
                checkable: true
                autoExclusive: true
                checked: pagina.variante === "scuro"
                onClicked: pagina.variante = "scuro"
            }
            Controls.Button {
                text: qsTr("Automatico")
                checkable: true
                autoExclusive: true
                checked: pagina.variante === "auto"
                onClicked: pagina.variante = "auto"
            }
            Item { Layout.fillWidth: true }

            Controls.Button {
                text: qsTr("Applica")
                enabled: pagina.puoApplicare
                onClicked: pagina.esegui("set")
            }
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
