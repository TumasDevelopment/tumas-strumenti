import QtQuick
import org.kde.kirigami as Kirigami
import Tumas.Benvenuto 1.0

Kirigami.ApplicationWindow {
    id: finestra

    property string paletteApplicata: ""

    title: qsTr("Benvenuto in Tumas OS")
    width: 720
    height: 520
    minimumWidth: 480
    minimumHeight: 360
    visible: true

    readonly property bool operazioneInCorso: comandoTumas.operazioneInCorso || codaInstallazioni.inCorso
    property bool chiusuraConfermata: false

    onClosing: evento => {
        if (operazioneInCorso && !chiusuraConfermata) {
            evento.accepted = false
            avvisoChiusura.open()
        }
    }

    onOperazioneInCorsoChanged: {
        if (!operazioneInCorso)
            avvisoChiusura.close()
    }

    Kirigami.PromptDialog {
        id: avvisoChiusura
        objectName: "avvisoChiusura"
        title: qsTr("Operazione in corso")
        subtitle: qsTr("Se chiudi ora, l'operazione potrebbe non finire e non vedrai l'esito.")
        customFooterActions: [
            Kirigami.Action {
                text: qsTr("Resta")
                onTriggered: avvisoChiusura.close()
            },
            Kirigami.Action {
                text: qsTr("Chiudi comunque")
                onTriggered: {
                    avvisoChiusura.close()
                    finestra.chiusuraConfermata = true
                    finestra.close()
                    finestra.chiusuraConfermata = false
                }
            }
        ]
    }

    ComandoTumas { id: comandoTumas }
    StatoBenvenuto { id: statoBenvenuto }
    AppConsigliate { id: appConsigliate }
    CodaInstallazioni { id: codaInstallazioni }

    pageStack.defaultColumnWidth: finestra.width
    pageStack.globalToolBar.showNavigationButtons: Kirigami.ApplicationHeaderStyle.NoNavigationButtons
    pageStack.initialPage: PaginaIniziale {
        onAvantiRichiesto: {
            if (finestra.pageStack.depth === 1)
                finestra.pageStack.push(aspetto, {})
            else
                // La scorciatoia Indietro di Kirigami lascia le pagine successive nello stack.
                finestra.pageStack.goForward()
        }
    }

    Connections {
        target: finestra.pageStack

        function onCurrentItemChanged() {
            aspetto.letturaRichiesta = finestra.pageStack.currentItem === aspetto && !codaInstallazioni.inCorso
        }
    }

    Item {
        visible: false

        PaginaAspetto {
            id: aspetto
            property string paletteInApplicazione: ""
            signal paletteApplicata(string nome)

            comando: comandoTumas
            onOperazioneChanged: {
                if (operazione === "set")
                    paletteInApplicazione = paletteScelta
            }
            onPaletteApplicata: nome => finestra.paletteApplicata = nome
            onIndietroRichiesto: finestra.pageStack.pop()
            onProseguiRichiesto: finestra.pageStack.push(app, {})

            Connections {
                target: comandoTumas
                enabled: aspetto.paletteInApplicazione !== ""

                function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
                    if (codiceUscita === 0)
                        aspetto.paletteApplicata(aspetto.paletteInApplicazione)
                    aspetto.paletteInApplicazione = ""
                }

                function onFallito(errore) { aspetto.paletteInApplicazione = "" }
            }
        }

        PaginaApp {
            id: app
            comando: comandoTumas
            consigliate: appConsigliate
            coda: codaInstallazioni
            onIndietroRichiesto: finestra.pageStack.pop()
            onProseguiRichiesto: finestra.pageStack.push(finale, {})
        }

        PaginaFinale {
            id: finale
            stato: statoBenvenuto
            coda: codaInstallazioni
            paletteApplicata: finestra.paletteApplicata
            onIndietroRichiesto: finestra.pageStack.pop()
        }
    }
}
