import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import Tumas.Center 1.0

Kirigami.ApplicationWindow {
    id: finestra

    title: qsTr("Tumas Center")
    width: 800
    height: 600
    minimumWidth: 480
    minimumHeight: 360
    visible: true

    readonly property bool operazioneInCorso: comandoTumas.operazioneInCorso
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

    function mostraPagina(pagina) {
        if (pageStack.currentItem !== pagina) {
            pageStack.clear()
            pageStack.push(pagina, {})
            if (pagina !== sistema)
                pagina.letturaRichiesta = true
        }
    }

    ComandoTumas { id: comandoTumas }
    StatoSistema { id: statoSistema }
    Controls.ActionGroup { id: navigazione }

    globalDrawer: Kirigami.GlobalDrawer {
        modal: false
        drawerOpen: true
        actions: [
            Kirigami.Action {
                text: qsTr("Sistema")
                icon.name: "computer-symbolic"
                checkable: true
                Controls.ActionGroup.group: navigazione
                checked: finestra.pageStack.currentItem === sistema
                onTriggered: finestra.mostraPagina(sistema)
            },
            Kirigami.Action {
                text: qsTr("Questo PC")
                icon.name: "computer-laptop-symbolic"
                checkable: true
                Controls.ActionGroup.group: navigazione
                checked: finestra.pageStack.currentItem === pc
                onTriggered: finestra.mostraPagina(pc)
            },
            Kirigami.Action {
                text: qsTr("Aspetto")
                icon.name: "preferences-desktop-theme-global"
                checkable: true
                Controls.ActionGroup.group: navigazione
                checked: finestra.pageStack.currentItem === aspetto
                onTriggered: finestra.mostraPagina(aspetto)
            },
            Kirigami.Action {
                text: qsTr("Aggiornamenti")
                icon.name: "system-software-update"
                checkable: true
                Controls.ActionGroup.group: navigazione
                checked: finestra.pageStack.currentItem === aggiornamenti
                onTriggered: finestra.mostraPagina(aggiornamenti)
            },
            Kirigami.Action {
                text: qsTr("Applicazioni")
                icon.name: "applications-all-symbolic"
                checkable: true
                Controls.ActionGroup.group: navigazione
                checked: finestra.pageStack.currentItem === applicazioni
                onTriggered: finestra.mostraPagina(applicazioni)
            },
            Kirigami.Action {
                text: qsTr("Programmi Windows")
                icon.name: "application-x-ms-dos-executable"
                checkable: true
                Controls.ActionGroup.group: navigazione
                checked: finestra.pageStack.currentItem === compat
                onTriggered: finestra.mostraPagina(compat)
            },
            Kirigami.Action {
                text: qsTr("Librerie e codec")
                icon.name: "applications-multimedia-symbolic"
                checkable: true
                Controls.ActionGroup.group: navigazione
                checked: finestra.pageStack.currentItem === librerie
                onTriggered: finestra.mostraPagina(librerie)
            },
            Kirigami.Action {
                text: qsTr("Migra da Windows")
                icon.name: "folder-download-symbolic"
                checkable: true
                Controls.ActionGroup.group: navigazione
                checked: finestra.pageStack.currentItem === migra
                onTriggered: finestra.mostraPagina(migra)
            }
        ]
    }

    pageStack.initialPage: sistema

    Item {
        visible: false
        PaginaSistema {
            id: sistema
            comando: comandoTumas
            stato: statoSistema
        }
        PaginaPc {
            id: pc
            comando: comandoTumas
        }
        PaginaAspetto {
            id: aspetto
            comando: comandoTumas
        }
        PaginaAggiornamenti {
            id: aggiornamenti
            comando: comandoTumas
            stato: statoSistema
        }
        PaginaApplicazioni {
            id: applicazioni
            comando: comandoTumas
        }
        PaginaCompat {
            id: compat
            comando: comandoTumas
        }
        PaginaLibrerie {
            id: librerie
            comando: comandoTumas
        }
        PaginaMigra {
            id: migra
            comando: comandoTumas
        }
    }

    component PaginaSistema: Kirigami.ScrollablePage {
        id: pagina

        required property ComandoTumas comando
        required property StatoSistema stato
        property bool letturaInCorso: false
        property bool datiDisponibili: false

        title: qsTr("Sistema")

        function aggiornaInformazioni() {
            if (comando.occupato)
                return

            messaggio.text = ""
            letturaInCorso = true
            comando.esegui(["status", "--json"], comando.timeoutBreve)
        }

        Component.onCompleted: aggiornaInformazioni()

        Connections {
            target: pagina.comando
            enabled: pagina.letturaInCorso

            function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
                pagina.letturaInCorso = false
                if (codiceUscita === 0) {
                    if (pagina.stato.aggiorna(uscitaStandard))
                        pagina.datiDisponibili = true
                    else
                        messaggio.text = pagina.stato.errore
                } else {
                    const dettaglio = erroriStandard.trim()
                    const esito = qsTr("Codice di uscita: %1.").arg(codiceUscita)
                    messaggio.text = dettaglio ? esito + " " + dettaglio : esito
                }
            }

            function onFallito(errore) {
                pagina.letturaInCorso = false
                messaggio.text = errore
            }
        }

        ColumnLayout {
            spacing: Kirigami.Units.largeSpacing

            Kirigami.InlineMessage {
                id: messaggio
                Layout.fillWidth: true
                type: Kirigami.MessageType.Error
                visible: text.length > 0
            }

            GridLayout {
                Layout.fillWidth: true
                visible: pagina.datiDisponibili
                columns: 2
                columnSpacing: Kirigami.Units.largeSpacing

                Controls.Label { text: qsTr("Immagine avviata") }
                Controls.Label {
                    Layout.fillWidth: true
                    text: pagina.stato.immagine
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                }

                Controls.Label { text: qsTr("Versione") }
                Controls.Label { text: pagina.stato.versione; textFormat: Text.PlainText }

                Controls.Label { text: qsTr("Digest") }
                Controls.Label { text: pagina.stato.digest; textFormat: Text.PlainText }
            }

            Controls.Label {
                Layout.fillWidth: true
                visible: pagina.datiDisponibili
                text: pagina.stato.haAggiornamento
                    ? qsTr("Aggiornamento pronto: %1 (%2)")
                        .arg(pagina.stato.versioneAggiornamento).arg(pagina.stato.digestAggiornamento)
                    : qsTr("Nessun aggiornamento pronto")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
            }

            Controls.Label {
                visible: pagina.datiDisponibili
                text: pagina.stato.rollback
                    ? qsTr("Versione precedente disponibile")
                    : qsTr("Nessuna versione precedente")
            }

            Controls.Button {
                text: qsTr("Aggiorna informazioni")
                enabled: !pagina.comando.occupato
                onClicked: pagina.aggiornaInformazioni()
            }
        }
    }
}
