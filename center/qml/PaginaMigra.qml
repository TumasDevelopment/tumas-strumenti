import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ScrollablePage {
    id: pagina

    required property var comando
    property bool letturaRichiesta: false
    property string operazione: ""
    property var ricerca: null
    property var escluse: []
    property var scelteSimulate: null
    property var riepilogo: null
    property string avviso: ""
    property string erroreRicerca: ""
    property string erroreMigra: ""

    // Un profilo grande può richiedere più di timeoutOperazione. Interrompere la
    // copia lascerebbe il lavoro a metà.
    readonly property int timeoutMigra: 86400000
    readonly property bool disponibile: !comando.occupato && operazione === "" && !letturaRichiesta
    readonly property var profili: ricerca?.profili ?? []
    readonly property var profilo: profili[sceltaProfilo.currentIndex] ?? null
    readonly property bool haOneDrive: profilo !== null
        && profilo.cartelle.some(cartella => cartella.nome.startsWith("OneDrive/"))
    readonly property var tipiCartelle: [
        { id: "desktop", titolo: qsTr("Scrivania"), nomi: ["Desktop", "OneDrive/Desktop", "OneDrive/Scrivania"] },
        { id: "documents", titolo: qsTr("Documenti"), nomi: ["Documents", "OneDrive/Documents", "OneDrive/Documenti"] },
        { id: "pictures", titolo: qsTr("Immagini"), nomi: ["Pictures", "OneDrive/Pictures", "OneDrive/Immagini"] },
        { id: "music", titolo: qsTr("Musica"), nomi: ["Music"] },
        { id: "videos", titolo: qsTr("Video"), nomi: ["Videos"] },
        { id: "downloads", titolo: qsTr("Scaricati"), nomi: ["Downloads"] }
    ]
    readonly property var cartelle: profilo === null ? [] : tipiCartelle.map(tipo => ({
        id: tipo.id, titolo: tipo.titolo,
        presenti: profilo.cartelle.filter(cartella => tipo.nomi.includes(cartella.nome))
    })).filter(tipo => tipo.presenti.length > 0)
    readonly property var argomentiCopia: {
        const selezionato = profilo
        if (selezionato === null)
            return []
        const elenco = cartelle.filter(tipo => !escluse.includes(tipo.id)).map(tipo => tipo.id)
        if (elenco.length === 0)
            return []
        const argomenti = ["migrate", "copy", "--from", selezionato.radice]
        if (haOneDrive && copiaOneDrive.checked)
            argomenti.push("--onedrive")
        return argomenti.concat("--folders", elenco.join(","))
    }
    readonly property bool puoSimulare: disponibile && argomentiCopia.length > 0
    readonly property bool puoCopiare: puoSimulare && scelteSimulate !== null && riepilogo?.prova === true

    title: qsTr("Migra da Windows")

    onProfiloChanged: {
        escluse = []
        copiaOneDrive.checked = false
    }
    onArgomentiCopiaChanged: azzeraEsito()
    onLetturaRichiestaChanged: {
        if (letturaRichiesta)
            azzeraEsito()
    }

    function azzeraEsito() {
        scelteSimulate = null
        riepilogo = null
        avviso = ""
        erroreMigra = ""
    }

    function dimensione(byte) {
        if (byte < 1024)
            return qsTr("%1 byte").arg(byte)
        if (byte >= 1073741824)
            return qsTr("%1 GiB").arg((byte / 1073741824).toLocaleString(Qt.locale(), "f", 1))
        if (byte >= 1048576)
            return qsTr("%1 MiB").arg((byte / 1048576).toLocaleString(Qt.locale(), "f", 1))
        return qsTr("%1 KiB").arg((byte / 1024).toLocaleString(Qt.locale(), "f", 1))
    }

    function statistiche(tipo) {
        const presenti = tipo.presenti.filter(voce => copiaOneDrive.checked || !voce.nome.startsWith("OneDrive/"))
        const file = presenti.reduce((somma, voce) => somma + voce.file, 0)
        const byte = presenti.reduce((somma, voce) => somma + voce.byte, 0)
        return qsTr("%1 (%2 file, %3)").arg(tipo.titolo).arg(file).arg(dimensione(byte))
    }

    function conta(valore) {
        return Number.isInteger(valore) && valore >= 0
    }

    function elencoValido(elenco, valida) {
        return Array.isArray(elenco) && elenco.every(valida)
    }

    function ricercaValida(dati) {
        return dati && elencoValido(dati.profili, profilo => profilo && typeof profilo.nome === "string"
            && typeof profilo.radice === "string" && profilo.radice.length > 0
            && elencoValido(profilo.cartelle, voce => voce && typeof voce.nome === "string"
                && typeof voce.percorso === "string" && conta(voce.file) && conta(voce.byte)))
            && elencoValido(dati.ntfs_non_montate, voce => voce && typeof voce.percorso === "string"
                && (voce.etichetta == null || typeof voce.etichetta === "string"))
            && elencoValido(dati.bitlocker, voce => voce && typeof voce.percorso === "string")
            && elencoValido(dati.errori, voce => voce && typeof voce.percorso === "string"
                && typeof voce.messaggio === "string")
    }

    function riepilogoValido(dati) {
        const percorso = voce => typeof voce === "string"
        return dati && dati.prova === (operazione === "simula")
            && ["copiati", "gia_presenti", "saltati", "errori", "byte"].every(chiave => conta(dati[chiave]))
            && elencoValido(dati.onedrive_non_copiate, percorso)
            && (dati.onedrive_solo_cloud === undefined || elencoValido(dati.onedrive_solo_cloud, percorso))
            && (dati.onedrive_omonimi === undefined || elencoValido(dati.onedrive_omonimi, percorso))
    }

    function eseguiCopia(prova) {
        if (prova ? !puoSimulare : !puoCopiare)
            return
        const argomenti = prova ? argomentiCopia : scelteSimulate
        azzeraEsito()
        if (prova)
            scelteSimulate = argomenti
        operazione = prova ? "simula" : "copia"
        comando.esegui(argomenti.concat(prova ? ["--dry-run", "--json"] : ["--json"]), timeoutMigra)
    }

    function termina(errore) {
        if (operazione === "find") {
            erroreRicerca = errore
        } else {
            erroreMigra = errore
            scelteSimulate = null
        }
        operazione = ""
    }

    // Aspetta che il comando condiviso abbia consegnato l'esito precedente.
    Timer {
        interval: 0
        running: pagina.letturaRichiesta && pagina.operazione === "" && !pagina.comando.occupato
        onTriggered: {
            pagina.operazione = "find"
            pagina.letturaRichiesta = false
            pagina.erroreRicerca = ""
            pagina.comando.esegui(["migrate", "find", "--json"], pagina.comando.timeoutLungo)
        }
    }

    Connections {
        target: pagina.comando
        enabled: pagina.operazione !== ""

        function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
            let dati = null
            try {
                dati = JSON.parse(uscitaStandard)
            } catch (errore) {
                // Un errore del comando può arrivare senza JSON.
            }
            const dettaglio = erroriStandard.trim()
            const errore = codiceUscita === 0 ? qsTr("Risposta di tumas non valida.")
                : dettaglio || qsTr("Operazione non riuscita (codice %1).").arg(codiceUscita)
            if (pagina.operazione === "find" && codiceUscita === 0 && pagina.ricercaValida(dati)) {
                const radice = pagina.profilo?.radice
                pagina.ricerca = dati
                sceltaProfilo.currentIndex = radice === undefined && dati.profili.length === 1 ? 0
                    : dati.profili.findIndex(profilo => profilo.radice === radice)
                pagina.termina("")
            } else if (pagina.operazione !== "find" && pagina.riepilogoValido(dati)) {
                pagina.riepilogo = dati
                if (codiceUscita !== 0) {
                    pagina.avviso = qsTr("Operazione completata con errori.")
                    pagina.erroreMigra = dettaglio
                }
                if (codiceUscita !== 0 && codiceUscita !== 1)
                    pagina.scelteSimulate = null
                pagina.operazione = ""
            } else {
                pagina.termina(errore)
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

    component Dettagli: Controls.ScrollView {
        id: area
        property alias text: contenuto.text
        Layout.fillWidth: true
        Layout.preferredWidth: 0
        Layout.preferredHeight: Math.min(contenuto.implicitHeight, 8 * Kirigami.Units.gridUnit)
        contentWidth: availableWidth
        visible: text.length > 0
        clip: true

        Etichetta {
            id: contenuto
            width: area.availableWidth
        }
    }

    component Elenco: ColumnLayout {
        property string intestazione
        property string istruzioni
        property var percorsi: []
        Layout.fillWidth: true
        visible: percorsi.length > 0

        Etichetta { text: intestazione; font.bold: true }
        Dettagli { text: percorsi.join("\n") }
        Etichetta { text: istruzioni; visible: text.length > 0 }
    }

    Kirigami.PromptDialog {
        id: conferma
        objectName: "confermaCopia"
        title: qsTr("Confermare la copia?")
        subtitle: pagina.riepilogo === null ? "" : qsTr(
            "Da copiare: %1 file (%2). I file già presenti non vengono sovrascritti e il disco di Windows non viene modificato.")
            .arg(pagina.riepilogo.copiati).arg(pagina.dimensione(pagina.riepilogo.byte))
        customFooterActions: [
            Kirigami.Action {
                text: qsTr("Copia")
                enabled: pagina.puoCopiare
                onTriggered: {
                    if (conferma.opened && pagina.puoCopiare) {
                        conferma.close()
                        pagina.eseguiCopia(false)
                    }
                }
            },
            Kirigami.Action {
                text: qsTr("Annulla")
                enabled: !pagina.comando.occupato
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
        Controls.Button {
            objectName: "cercaProfili"
            text: qsTr("Cerca di nuovo")
            enabled: pagina.disponibile
            onClicked: pagina.letturaRichiesta = true
        }
        Etichetta {
            objectName: "ricercaInCorso"
            visible: pagina.operazione === "find"
            text: qsTr("Ricerca dei profili in corso…")
        }
        Dettagli { objectName: "erroreRicerca"; text: pagina.erroreRicerca }
        Etichetta {
            objectName: "nessunProfilo"
            visible: pagina.ricerca !== null && pagina.profili.length === 0 && pagina.operazione !== "find"
            text: qsTr("Nessun profilo di Windows trovato sui dischi montati.")
        }

        Elenco {
            objectName: "ntfsNonMontate"
            intestazione: qsTr("Partizioni NTFS non montate")
            percorsi: (pagina.ricerca?.ntfs_non_montate ?? []).map(voce =>
                voce.etichetta ? qsTr("%1 (%2)").arg(voce.percorso).arg(voce.etichetta) : voce.percorso)
            istruzioni: qsTr("Aprile in Dolphin e cerca di nuovo.")
        }
        Elenco {
            objectName: "bitlocker"
            intestazione: qsTr("Partizioni BitLocker")
            percorsi: (pagina.ricerca?.bitlocker ?? []).map(voce => voce.percorso)
            istruzioni: qsTr("Sbloccale in Dolphin con la password o la chiave di ripristino.")
        }
        Elenco {
            objectName: "erroriLettura"
            intestazione: qsTr("Errori di lettura")
            percorsi: (pagina.ricerca?.errori ?? []).map(voce => qsTr("%1: %2").arg(voce.percorso).arg(voce.messaggio))
        }

        Controls.ComboBox {
            id: sceltaProfilo
            objectName: "sceltaProfilo"
            Layout.fillWidth: true
            visible: pagina.profili.length > 0
            enabled: pagina.disponibile
            currentIndex: -1
            displayText: currentIndex < 0 ? qsTr("Scegli un profilo") : metricheProfilo.elidedText
            Accessible.name: currentIndex < 0 ? qsTr("Scegli un profilo") : qsTr("Profilo: %1").arg(currentText)
            model: pagina.profili.map(profilo => qsTr("%1 (%2)").arg(profilo.nome).arg(profilo.radice))
            TextMetrics {
                id: metricheProfilo
                font: sceltaProfilo.font
                text: sceltaProfilo.currentText
                elide: Text.ElideMiddle
                elideWidth: Math.max(0, sceltaProfilo.width - sceltaProfilo.leftPadding
                                     - sceltaProfilo.rightPadding - 2 * Kirigami.Units.gridUnit)
            }
            delegate: Controls.ItemDelegate {
                id: opzione
                required property string modelData
                required property int index
                width: ListView.view ? ListView.view.width : sceltaProfilo.width
                text: modelData
                highlighted: sceltaProfilo.highlightedIndex === index
                contentItem: Etichetta {
                    text: opzione.text
                    color: opzione.highlighted ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
                }
            }
        }
        Repeater {
            model: pagina.cartelle
            Controls.CheckBox {
                required property var modelData
                objectName: "cartella-" + modelData.id
                text: pagina.statistiche(modelData)
                enabled: pagina.disponibile
                checked: !pagina.escluse.includes(modelData.id)
                onCheckedChanged: {
                    if (modelData && checked === pagina.escluse.includes(modelData.id))
                        pagina.escluse = checked ? pagina.escluse.filter(id => id !== modelData.id)
                            : pagina.escluse.concat(modelData.id)
                }
            }
        }
        Controls.CheckBox {
            id: copiaOneDrive
            objectName: "copiaOneDrive"
            text: qsTr("Copia anche i file di OneDrive")
            enabled: pagina.disponibile
            visible: pagina.haOneDrive
        }
        RowLayout {
            visible: pagina.profilo !== null
            Controls.Button {
                objectName: "simula"
                text: qsTr("Simula")
                enabled: pagina.puoSimulare
                onClicked: pagina.eseguiCopia(true)
            }
            Controls.Button {
                objectName: "copia"
                text: qsTr("Copia")
                enabled: pagina.puoCopiare
                onClicked: if (pagina.puoCopiare) conferma.open()
            }
        }

        Etichetta {
            objectName: "riepilogoMigra"
            visible: pagina.riepilogo !== null
            text: {
                const dati = pagina.riepilogo
                if (dati === null)
                    return ""
                const esito = dati.prova ? qsTr("Da copiare: %1 file (%2)") : qsTr("Copiati: %1 file (%2)")
                return esito.arg(dati.copiati).arg(pagina.dimensione(dati.byte)) + "\n"
                    + qsTr("Già presenti: %1 · Saltati: %2 · Errori: %3").arg(dati.gia_presenti)
                        .arg(dati.saltati).arg(dati.errori)
            }
        }
        Kirigami.InlineMessage {
            objectName: "avvisoMigra"
            Layout.fillWidth: true
            type: Kirigami.MessageType.Warning
            visible: text.length > 0
            text: pagina.avviso
        }
        Dettagli { objectName: "erroreMigra"; text: pagina.erroreMigra }
        Elenco {
            intestazione: qsTr("File solo nel cloud")
            percorsi: pagina.riepilogo?.onedrive_solo_cloud ?? []
            istruzioni: qsTr("Aprili in Windows o scaricali dal sito di OneDrive.")
        }
        Elenco {
            intestazione: qsTr("File omonimi non copiati")
            percorsi: pagina.riepilogo?.onedrive_omonimi ?? []
        }
        Elenco {
            intestazione: qsTr("Cartelle OneDrive non copiate")
            percorsi: pagina.riepilogo?.onedrive_non_copiate ?? []
        }
    }
}
