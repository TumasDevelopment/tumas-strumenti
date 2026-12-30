import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ScrollablePage {
    id: pagina

    required property var comando
    property bool letturaRichiesta: false
    property bool elencoRichiesto: false
    property string operazione: ""
    property var statoPc: null
    property var programmi: null
    readonly property var programmiFiltrati: {
        const ricerca = campoRicerca.text.toLowerCase()
        return programmi === null ? [] : programmi.filter(voce => voce.nome.toLowerCase().includes(ricerca))
    }

    title: qsTr("Programmi Windows")

    function installazione(presente) {
        return presente ? qsTr("installato") : qsTr("non installato")
    }

    function attivazione(attivo) {
        return attivo ? qsTr("attivo") : qsTr("non attivo")
    }

    function testoSupporto(stato) {
        switch (stato) {
        case "funziona": return qsTr("Funziona")
        case "parziale": return qsTr("Funziona in parte")
        case "non funziona": return qsTr("Non funziona")
        default: return stato
        }
    }

    function testoVia(via) {
        switch (via) {
        case "bottles": return qsTr("Con Bottles")
        case "steam": return qsTr("Con Steam")
        case "heroic": return qsTr("Con Heroic")
        case "wine": return qsTr("Con Wine")
        case "nessuna": return ""
        default: return via
        }
    }

    function termina(errore) {
        if (operazione === "status") {
            erroreStato.text = errore
            elencoRichiesto = true
        } else {
            erroreElenco.text = errore
        }
        operazione = ""
    }

    // Rimanda ogni lettura al prossimo giro, dopo la consegna dell'esito precedente.
    Timer {
        interval: 0
        running: (pagina.letturaRichiesta || pagina.elencoRichiesto)
            && pagina.operazione === "" && !pagina.comando.occupato
        onTriggered: {
            if (pagina.elencoRichiesto) {
                pagina.operazione = "list"
                pagina.elencoRichiesto = false
                erroreElenco.text = ""
            } else {
                pagina.operazione = "status"
                pagina.letturaRichiesta = false
                erroreStato.text = ""
            }
            pagina.comando.esegui(["compat", pagina.operazione, "--json"], pagina.comando.timeoutBreve)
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

            try {
                const dati = JSON.parse(uscitaStandard)
                if (pagina.operazione === "status") {
                    if (dati === null || typeof dati !== "object" || Array.isArray(dati))
                        throw new TypeError()
                    pagina.statoPc = dati
                } else {
                    if (!Array.isArray(dati) || !dati.every(voce => voce && typeof voce.nome === "string"))
                        throw new TypeError()
                    pagina.programmi = dati
                }
                pagina.termina("")
            } catch (errore) {
                pagina.termina(qsTr("Risposta di tumas non valida."))
            }
        }

        function onFallito(errore) {
            pagina.termina(errore)
        }
    }

    component MessaggioErrore: Kirigami.InlineMessage {
        id: messaggio
        Layout.fillWidth: true
        type: Kirigami.MessageType.Error
        visible: text.length > 0
        implicitHeight: visible ? implicitContentHeight + topPadding + bottomPadding : 0
        contentItem: Controls.Label {
            text: messaggio.text
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
    }

    component Etichetta: Controls.Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Kirigami.Heading { text: qsTr("Sul tuo PC"); level: 2 }

        MessaggioErrore { id: erroreStato; objectName: "erroreStato" }

        ColumnLayout {
            Layout.fillWidth: true
            visible: pagina.statoPc !== null

            Repeater {
                model: {
                    const stato = pagina.statoPc
                    if (stato === null)
                        return []
                    return [
                        ["statoWine", qsTr("Wine"), stato.wine || qsTr("non installato")],
                        ["statoBottles", qsTr("Bottles"), pagina.installazione(stato.bottles)],
                        ["statoSteam", qsTr("Steam"), pagina.installazione(stato.steam)],
                        ["statoHeroic", qsTr("Heroic"), pagina.installazione(stato.heroic)],
                        ["statoDxvk", qsTr("DXVK"), pagina.installazione(stato.dxvk)],
                        ["statoNtsync", qsTr("NTSYNC"), pagina.attivazione(stato.ntsync)],
                        ["statoGamemode", qsTr("GameMode"), pagina.attivazione(stato.gamemode)]
                    ]
                }

                Etichetta {
                    required property var modelData
                    objectName: modelData[0]
                    text: qsTr("%1: %2").arg(modelData[1]).arg(modelData[2])
                }
            }

            Etichetta {
                visible: pagina.statoPc !== null
                    && (!pagina.statoPc.bottles || !pagina.statoPc.steam || !pagina.statoPc.heroic)
                text: qsTr("Puoi installare Bottles, Steam e Heroic dalla pagina Applicazioni.")
            }
        }

        Controls.Button {
            objectName: "aggiornaCompat"
            text: qsTr("Aggiorna informazioni")
            enabled: !pagina.comando.occupato
            onClicked: pagina.letturaRichiesta = true
        }

        Kirigami.Heading { text: qsTr("Programmi conosciuti"); level: 2 }

        MessaggioErrore { id: erroreElenco; objectName: "erroreElenco" }

        Controls.TextField {
            id: campoRicerca
            objectName: "cercaProgramma"
            Layout.fillWidth: true
            placeholderText: qsTr("Cerca un programma")
        }

        Etichetta {
            objectName: "nessunProgramma"
            visible: pagina.programmi !== null && pagina.programmiFiltrati.length === 0
            text: pagina.programmi !== null && pagina.programmi.length === 0
                ? qsTr("Nessun programma nell'elenco.") : qsTr("Nessun programma trovato.")
        }

        Repeater {
            model: pagina.programmiFiltrati

            ColumnLayout {
                id: riga
                required property var modelData
                Layout.fillWidth: true

                Etichetta {
                    objectName: "programma-" + riga.modelData.nome
                    text: riga.modelData.nome
                    font.bold: true
                }
                Etichetta { text: pagina.testoSupporto(riga.modelData.stato) }
                Etichetta {
                    text: pagina.testoVia(riga.modelData.via)
                    visible: text.length > 0
                }
                Etichetta {
                    text: riga.modelData.nota || ""
                    visible: text.length > 0
                }
                Controls.Button {
                    text: qsTr("Cerca su ProtonDB")
                    visible: typeof riga.modelData.protondb === "string"
                        && riga.modelData.protondb.startsWith("https://www.protondb.com/")
                    onClicked: Qt.openUrlExternally(riga.modelData.protondb)
                }
            }
        }
    }
}
