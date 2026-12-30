import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ScrollablePage {
    id: pagina

    required property var comando
    property bool letturaRichiesta: false
    property string operazione: ""
    property var hardware: null

    title: qsTr("Questo PC")

    function memoria(byte) {
        return byte == null ? null
            : qsTr("%1 GiB").arg((byte / (1024 * 1024 * 1024)).toLocaleString(Qt.locale("it_IT"), "f", 1))
    }

    function secureBoot(stato) {
        switch (stato) {
        case "attivo": return qsTr("attivo")
        case "spento": return qsTr("spento")
        default: return qsTr("sconosciuto")
        }
    }

    function termina(errore) {
        const messaggio = operazione === "hardware" ? erroreHardware : erroreRapporto
        messaggio.text = errore
        operazione = ""
    }

    Timer {
        interval: 0
        running: pagina.letturaRichiesta && pagina.operazione === "" && !pagina.comando.occupato
        onTriggered: {
            pagina.operazione = "hardware"
            pagina.letturaRichiesta = false
            erroreHardware.text = ""
            pagina.comando.esegui(["hardware", "--json"], pagina.comando.timeoutBreve)
        }
    }

    Connections {
        target: pagina.comando
        enabled: pagina.operazione !== ""

        function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
            if (codiceUscita !== 0) {
                pagina.termina(erroriStandard.trim()
                    || qsTr("Operazione non riuscita (codice %1).").arg(codiceUscita))
                return
            }

            if (pagina.operazione === "report") {
                esitoRapporto.text = uscitaStandard.replace(/\s+$/, "")
                pagina.termina("")
                return
            }

            try {
                const dati = JSON.parse(uscitaStandard)
                if (dati === null || typeof dati !== "object" || Array.isArray(dati))
                    throw new TypeError()
                pagina.hardware = dati
                pagina.termina("")
            } catch (errore) {
                pagina.termina(qsTr("Risposta di tumas non valida."))
            }
        }

        function onFallito(errore) {
            pagina.termina(errore)
        }
    }

    component Etichetta: Controls.Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }

    component MessaggioErrore: Kirigami.InlineMessage {
        id: messaggio
        Layout.fillWidth: true
        type: Kirigami.MessageType.Error
        visible: text.length > 0
        implicitHeight: visible ? implicitContentHeight + topPadding + bottomPadding : 0
        contentItem: Etichetta { text: messaggio.text }
    }

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        MessaggioErrore { id: erroreHardware; objectName: "erroreHardware" }

        ColumnLayout {
            Layout.fillWidth: true
            visible: pagina.hardware !== null

            Repeater {
                model: {
                    const dati = pagina.hardware
                    if (dati === null)
                        return []
                    return [
                        ["pcSistema", qsTr("Sistema"), dati.sistema],
                        ["pcVersione", qsTr("Versione"), dati.versione],
                        ["pcKernel", qsTr("Kernel"), dati.kernel],
                        ["pcProcessore", qsTr("Processore"), dati.processore],
                        ["pcProcessoriLogici", qsTr("Processori logici"), dati.processori_logici],
                        ["pcMemoria", qsTr("Memoria"), pagina.memoria(dati.ram_byte)],
                        ["pcAvvio", qsTr("Avvio"), dati.uefi == null ? null : (dati.uefi ? qsTr("UEFI") : qsTr("BIOS"))],
                        ["pcSecureBoot", qsTr("Secure Boot"), pagina.secureBoot(dati.secure_boot)],
                        ["pcTpm", qsTr("TPM"), dati.tpm == null ? null : (dati.tpm ? qsTr("presente") : qsTr("assente"))],
                        ["pcVirtuale", qsTr("Macchina virtuale"), dati.virtuale === "nessuna" ? qsTr("nessuna") : dati.virtuale]
                    ]
                }

                Etichetta {
                    required property var modelData
                    objectName: modelData[0]
                    text: qsTr("%1: %2").arg(modelData[1]).arg(modelData[2] ?? qsTr("sconosciuto"))
                }
            }

            Kirigami.Heading { text: qsTr("Dispositivi"); level: 2 }

            Etichetta {
                objectName: "dispositiviVuoti"
                visible: !pagina.hardware?.dispositivi?.length
                text: pagina.hardware?.dispositivi == null
                    ? qsTr("Dispositivi non rilevati.") : qsTr("Nessun dispositivo trovato.")
            }

            Repeater {
                model: pagina.hardware?.dispositivi ?? []

                ColumnLayout {
                    id: dispositivo
                    required property var modelData
                    Layout.fillWidth: true

                    Etichetta { text: dispositivo.modelData.tipo; font.bold: true }
                    Etichetta { text: dispositivo.modelData.nome }
                    Etichetta { text: qsTr("Driver: %1").arg(dispositivo.modelData.driver) }
                }
            }

            ColumnLayout {
                objectName: "sezioneAvvisi"
                Layout.fillWidth: true
                visible: (pagina.hardware?.avvisi?.length ?? 0) > 0

                Kirigami.Heading { text: qsTr("Avvisi"); level: 2 }

                Repeater {
                    model: pagina.hardware?.avvisi ?? []

                    Etichetta {
                        required property string modelData
                        text: modelData
                    }
                }
            }
        }

        Controls.Button {
            objectName: "aggiornaPc"
            text: qsTr("Aggiorna informazioni")
            enabled: !pagina.comando.occupato
            onClicked: pagina.letturaRichiesta = true
        }

        Kirigami.Heading { text: qsTr("Rapporto per l'assistenza"); level: 2 }

        Etichetta {
            text: qsTr("Il rapporto resta sul PC, non viene inviato e va riletto prima di condividerlo.")
        }

        Controls.Button {
            objectName: "creaRapporto"
            text: qsTr("Crea rapporto")
            enabled: !pagina.comando.occupato
            onClicked: {
                esitoRapporto.text = ""
                erroreRapporto.text = ""
                pagina.operazione = "report"
                pagina.comando.esegui(["report"], pagina.comando.timeoutOperazione)
            }
        }

        Etichetta {
            objectName: "rapportoInCorso"
            visible: pagina.operazione === "report"
            text: qsTr("Creazione del rapporto in corso…")
        }

        Etichetta {
            id: esitoRapporto
            objectName: "esitoRapporto"
            visible: text.length > 0
        }

        MessaggioErrore { id: erroreRapporto; objectName: "erroreRapporto" }
    }
}
