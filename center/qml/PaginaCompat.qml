import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.ScrollablePage {
    id: pagina

    required property var comando
    property bool letturaRichiesta: false
    property var lettureInAttesa: []
    property string operazione: ""
    property var statoPc: null
    property var programmi: null
    property var dualboot: null
    property var vm: null
    property var componenti: null
    property bool statoAppNoto: false
    readonly property bool disponibile: !comando.occupato && operazione === ""
        && !letturaRichiesta && lettureInAttesa.length === 0
    readonly property bool wineSistema: statoPc !== null
        && typeof statoPc.wine === "string" && statoPc.wine.length > 0
    readonly property var requisitiVm: ({
        virtualizzazione: qsTr("virtualizzazione"),
        kvm: qsTr("KVM"),
        ram: qsTr("RAM"),
        spazio: qsTr("spazio libero"),
        winboat: qsTr("WinBoat"),
        podman: qsTr("Podman"),
        podman_compose: qsTr("podman-compose"),
        freerdp: qsTr("FreeRDP")
    })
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
        const messaggi = {
            status: erroreStato, list: erroreElenco, dualboot: erroreDualboot,
            vm: erroreVm, add: erroreComponenti, componente: erroreComponenti,
            install: erroreInstallazione
        }
        messaggi[operazione].text = errore
        operazione = ""
    }

    function datoOpzionale(valore, tipo) {
        return valore === null || typeof valore === tipo
    }

    function dualbootValido(dati) {
        const partizioneValida = voce => voce && typeof voce.percorso === "string"
            && typeof voce.dimensione === "string"
        return datoOpzionale(dati.windows, "boolean") && datoOpzionale(dati.orologio_locale, "boolean")
            && (dati.ntfs === null || (Array.isArray(dati.ntfs) && dati.ntfs.every(voce =>
                partizioneValida(voce) && datoOpzionale(voce.etichetta, "string")
                && datoOpzionale(voce.montaggio, "string"))))
            && (dati.bitlocker === null || (Array.isArray(dati.bitlocker)
                && dati.bitlocker.every(partizioneValida)))
    }

    function vmValida(dati) {
        return datoOpzionale(dati.virtualizzazione, "boolean") && typeof dati.kvm === "boolean"
            && datoOpzionale(dati.ram_byte, "number") && datoOpzionale(dati.spazio_libero_byte, "number")
            && [null, "consigliata", "sufficiente", "insufficiente"].includes(dati.ram_livello)
            && typeof dati.pronto === "boolean" && Array.isArray(dati.mancanti)
            && dati.mancanti.every(voce => typeof voce === "string")
            && dati.programmi && ["winboat", "podman", "podman_compose", "freerdp"].every(
                nome => typeof dati.programmi[nome] === "boolean")
    }

    function componentiValidi(dati) {
        return typeof dati.destinazione === "string" && Array.isArray(dati.componenti)
            && dati.componenti.every(voce => voce !== null && typeof voce === "object"
                && !Array.isArray(voce) && typeof voce.nome === "string"
                && typeof voce.titolo === "string" && typeof voce.scopo === "string"
                && typeof voce.dimensione_mb === "number" && typeof voce.licenza === "string"
                && datoOpzionale(voce.nota, "string"))
    }

    function testoPartizioni(partizioni, ntfs) {
        if (partizioni === null)
            return qsTr("sconosciute")
        if (partizioni.length === 0)
            return qsTr("nessuna")
        return "\n" + partizioni.map(voce => {
            if (!ntfs)
                return [voce.percorso, voce.dimensione].join(" — ")
            const etichetta = voce.etichetta ?? qsTr("senza etichetta")
            const montaggio = voce.montaggio === null
                ? qsTr("non montata") : qsTr("montata in %1").arg(voce.montaggio)
            return [voce.percorso, etichetta, voce.dimensione, montaggio].join(" — ")
        }).join("\n")
    }

    function gib(byte) {
        return qsTr("%1 GiB").arg((byte / (1024 * 1024 * 1024)).toLocaleString(Qt.locale(), "f", 1))
    }

    function testoRam(dati) {
        if (dati.ram_byte === null || dati.ram_livello === null)
            return qsTr("RAM: sconosciuta")
        const dimensione = gib(dati.ram_byte)
        switch (dati.ram_livello) {
        case "consigliata": return qsTr("RAM: %1 (consigliata)").arg(dimensione)
        case "sufficiente": return qsTr("RAM: %1 (sufficiente)").arg(dimensione)
        case "insufficiente": return qsTr("RAM: %1 (insufficiente). Servono almeno 8 GiB.").arg(dimensione)
        }
    }

    // Rimanda ogni lettura al prossimo giro, dopo la consegna dell'esito precedente.
    Timer {
        interval: 0
        running: (pagina.letturaRichiesta || pagina.lettureInAttesa.length > 0)
            && pagina.operazione === "" && !pagina.comando.occupato
        onTriggered: {
            if (pagina.lettureInAttesa.length === 0) {
                pagina.lettureInAttesa = ["status", "list", "dualboot", "vm", "add"]
                pagina.letturaRichiesta = false
                pagina.statoAppNoto = false
                erroreStato.text = ""
                erroreElenco.text = ""
                erroreDualboot.text = ""
                avvisoDualboot.text = ""
                erroreVm.text = ""
                avvisoVm.text = ""
                erroreComponenti.text = ""
                avvisoComponenti.text = ""
            }
            pagina.operazione = pagina.lettureInAttesa[0]
            pagina.lettureInAttesa = pagina.lettureInAttesa.slice(1)
            pagina.comando.esegui(["compat", pagina.operazione, "--json"], pagina.comando.timeoutBreve)
        }
    }

    Connections {
        target: pagina.comando
        enabled: pagina.operazione !== ""

        function onFinito(codiceUscita, uscitaStandard, erroriStandard) {
            if (codiceUscita !== 0) {
                if (pagina.operazione === "componente") {
                    esitoComponenti.text = ""
                    avvisoComponenti.text = ""
                }
                pagina.termina(erroriStandard.trim()
                    || qsTr("Operazione non riuscita (codice %1).").arg(codiceUscita))
                return
            }

            if (pagina.operazione === "componente") {
                esitoComponenti.text = qsTr(
                    "Componenti installati. Chiudi e riapri i programmi Windows già aperti.")
                avvisoComponenti.text = erroriStandard.trim()
                pagina.termina("")
                return
            }

            if (pagina.operazione === "install") {
                esitoCompat.text = qsTr("Installazione completata.")
                pagina.letturaRichiesta = true
                pagina.termina("")
                return
            }

            try {
                const dati = JSON.parse(uscitaStandard)
                if (pagina.operazione === "list") {
                    if (!Array.isArray(dati) || !dati.every(voce => voce && typeof voce.nome === "string"))
                        throw new TypeError()
                    pagina.programmi = dati
                } else {
                    if (dati === null || typeof dati !== "object" || Array.isArray(dati))
                        throw new TypeError()
                    switch (pagina.operazione) {
                    case "status":
                        pagina.statoPc = dati
                        pagina.statoAppNoto = true
                        break
                    case "dualboot":
                        if (!pagina.dualbootValido(dati))
                            throw new TypeError()
                        pagina.dualboot = dati
                        avvisoDualboot.text = erroriStandard.trim()
                        break
                    case "vm":
                        if (!pagina.vmValida(dati))
                            throw new TypeError()
                        pagina.vm = dati
                        avvisoVm.text = erroriStandard.trim()
                        break
                    case "add":
                        if (!pagina.componentiValidi(dati))
                            throw new TypeError()
                        pagina.componenti = dati
                        avvisoComponenti.text = erroriStandard.trim()
                        break
                    }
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

    component Messaggio: Kirigami.InlineMessage {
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
        Layout.minimumWidth: 0
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }

    Kirigami.PromptDialog {
        id: conferma
        objectName: "confermaCompat"
        property string nomeApplicazione
        property string idApplicazione
        title: qsTr("Installare %1?").arg(nomeApplicazione)
        subtitle: qsTr("L'applicazione viene installata da Flathub come applicazione di sistema. L'eventuale password la chiede polkit.")
        customFooterActions: [
            Kirigami.Action {
                text: qsTr("Installa")
                enabled: !pagina.comando.occupato
                onTriggered: {
                    if (!conferma.opened || !pagina.disponibile)
                        return
                    conferma.close()
                    erroreInstallazione.text = ""
                    esitoCompat.text = ""
                    pagina.operazione = "install"
                    pagina.comando.esegui(["install", conferma.idApplicazione, "--yes"],
                                          pagina.comando.timeoutOperazione)
                }
            },
            Kirigami.Action {
                text: qsTr("Annulla")
                onTriggered: conferma.close()
            }
        ]
    }

    Kirigami.PromptDialog {
        id: confermaComponente
        objectName: "confermaComponente"
        property var componente: null
        title: componente === null ? "" : componente.titolo
        preferredWidth: Kirigami.Units.gridUnit * 30
        onOpened: accettoLicenza.checked = false
        onClosed: accettoLicenza.checked = false

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Etichetta {
                objectName: "dettagliComponente"
                text: {
                    const componente = confermaComponente.componente
                    if (componente === null)
                        return ""
                    const destinazione = pagina.componenti === null
                        ? "" : pagina.componenti.destinazione
                    const righe = [
                        qsTr("Dimensione: circa %1 MB").arg(componente.dimensione_mb),
                        qsTr("Destinazione: %1").arg(destinazione),
                        qsTr("Provenienza: Microsoft"),
                        qsTr("Licenza: %1").arg(componente.licenza)
                    ]
                    if (componente.nota)
                        righe.push(componente.nota)
                    return righe.join("\n")
                }
            }
            Controls.CheckBox {
                id: accettoLicenza
                objectName: "accettoLicenza"
                text: qsTr("Ho letto e accetto la licenza")
                checked: false
            }
        }
        customFooterActions: [
            Kirigami.Action {
                text: qsTr("Installa")
                enabled: accettoLicenza.checked && !pagina.comando.occupato
                onTriggered: {
                    if (!confermaComponente.opened || !accettoLicenza.checked
                            || pagina.comando.occupato || !pagina.disponibile
                            || !pagina.wineSistema || confermaComponente.componente === null)
                        return
                    const nome = confermaComponente.componente.nome
                    confermaComponente.close()
                    erroreComponenti.text = ""
                    avvisoComponenti.text = ""
                    esitoComponenti.text = ""
                    pagina.operazione = "componente"
                    pagina.comando.esegui(["compat", "add", nome, "--accept-license"],
                                          pagina.comando.timeoutOperazione)
                }
            },
            Kirigami.Action {
                text: qsTr("Annulla")
                onTriggered: confermaComponente.close()
            }
        ]
    }

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Kirigami.Heading { text: qsTr("Sul tuo PC"); level: 2 }

        Messaggio { id: erroreStato; objectName: "erroreStato" }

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
                        ["statoDxvk", qsTr("DXVK"), pagina.attivazione(stato.dxvk)],
                        ["statoVkd3dProton", qsTr("VKD3D-Proton"), pagina.attivazione(stato.vkd3d_proton)],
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
        }

        Repeater {
            model: [
                ["bottles", qsTr("Bottles"), "com.usebottles.bottles"],
                ["steam", qsTr("Steam"), "com.valvesoftware.Steam"],
                ["heroic", qsTr("Heroic"), "com.heroicgameslauncher.hgl"]
            ]

            Controls.Button {
                required property var modelData
                objectName: "installa-" + modelData[0]
                text: qsTr("Installa %1").arg(modelData[1])
                visible: pagina.statoAppNoto && pagina.statoPc[modelData[0]] === false
                enabled: pagina.disponibile
                onClicked: {
                    conferma.nomeApplicazione = modelData[1]
                    conferma.idApplicazione = modelData[2]
                    conferma.open()
                }
            }
        }

        Messaggio {
            objectName: "operazioneInCorso"
            type: Kirigami.MessageType.Information
            visible: pagina.comando.operazioneInCorso
            text: qsTr("Operazione in corso. Può durare diversi minuti.")
        }
        Messaggio { id: esitoCompat; objectName: "esitoCompat"; type: Kirigami.MessageType.Positive }
        Messaggio { id: erroreInstallazione; objectName: "erroreInstallazione" }

        Controls.Button {
            objectName: "aggiornaCompat"
            text: qsTr("Aggiorna informazioni")
            enabled: pagina.disponibile
            onClicked: pagina.letturaRichiesta = true
        }

        Kirigami.Heading { text: qsTr("Dual boot con Windows"); level: 2 }
        Messaggio { id: erroreDualboot; objectName: "erroreDualboot" }
        Messaggio { id: avvisoDualboot; objectName: "avvisoDualboot"; type: Kirigami.MessageType.Warning }

        ColumnLayout {
            id: sezioneDualboot
            readonly property var dati: pagina.dualboot
            Layout.fillWidth: true
            visible: dati !== null

            Etichetta {
                objectName: "statoWindows"
                text: sezioneDualboot.dati === null ? "" : qsTr("Windows: %1").arg(
                    sezioneDualboot.dati.windows === null ? qsTr("sconosciuto")
                    : sezioneDualboot.dati.windows ? qsTr("rilevato") : qsTr("non rilevato"))
            }
            Etichetta {
                objectName: "statoOrologio"
                text: sezioneDualboot.dati === null ? "" : qsTr("Orologio: %1").arg(
                    sezioneDualboot.dati.orologio_locale === null ? qsTr("sconosciuto")
                    : sezioneDualboot.dati.orologio_locale ? qsTr("ora locale") : qsTr("UTC"))
            }
            Etichetta {
                objectName: "partizioniNtfs"
                text: sezioneDualboot.dati === null ? "" : qsTr("NTFS: %1")
                    .arg(pagina.testoPartizioni(sezioneDualboot.dati.ntfs, true))
            }
            Etichetta {
                objectName: "partizioniBitlocker"
                text: sezioneDualboot.dati === null ? "" : qsTr("BitLocker: %1")
                    .arg(pagina.testoPartizioni(sezioneDualboot.dati.bitlocker, false))
            }
            Etichetta {
                objectName: "consiglioOrologio"
                visible: sezioneDualboot.dati !== null && sezioneDualboot.dati.windows === true
                    && sezioneDualboot.dati.orologio_locale === false
                text: qsTr("Windows usa l'ora locale. Per allineare Tumas OS, esegui timedatectl set-local-rtc 1.")
            }
            Etichetta {
                objectName: "consiglioAvvioRapido"
                visible: sezioneDualboot.dati?.ntfs?.length > 0
                text: qsTr("Disattiva l'Avvio rapido di Windows per usare le partizioni NTFS senza rischi.")
            }
            Etichetta {
                objectName: "consiglioBitlocker"
                visible: sezioneDualboot.dati?.bitlocker?.length > 0
                text: qsTr("Le partizioni BitLocker si sbloccano in Dolphin con la password o la chiave di ripristino.")
            }
        }

        Kirigami.Heading { text: qsTr("Windows in macchina virtuale"); level: 2 }
        Messaggio { id: erroreVm; objectName: "erroreVm" }
        Messaggio { id: avvisoVm; objectName: "avvisoVm"; type: Kirigami.MessageType.Warning }

        ColumnLayout {
            id: sezioneVm
            readonly property var dati: pagina.vm
            Layout.fillWidth: true
            visible: dati !== null

            Etichetta {
                objectName: "prontoVm"
                text: sezioneVm.dati === null ? "" : sezioneVm.dati.pronto
                    ? qsTr("Pronto per Windows in macchina virtuale: sì")
                    : qsTr("Pronto per Windows in macchina virtuale: no. Manca: %1")
                        .arg(sezioneVm.dati.mancanti.map(voce => pagina.requisitiVm[voce] ?? voce).join(", "))
            }
            Etichetta {
                objectName: "statoVirtualizzazione"
                text: sezioneVm.dati === null ? "" : sezioneVm.dati.virtualizzazione === null
                    ? qsTr("Virtualizzazione: sconosciuta") : sezioneVm.dati.virtualizzazione
                        ? qsTr("Virtualizzazione: attiva")
                        : qsTr("Virtualizzazione: non attiva. Attiva VT-x o AMD-V nel BIOS o UEFI.")
            }
            Etichetta {
                objectName: "statoKvm"
                text: sezioneVm.dati === null ? "" : sezioneVm.dati.kvm
                    ? qsTr("KVM: disponibile") : qsTr("KVM: non disponibile")
            }
            Etichetta {
                objectName: "statoRam"
                text: sezioneVm.dati === null ? "" : pagina.testoRam(sezioneVm.dati)
            }
            Etichetta {
                objectName: "statoSpazio"
                text: {
                    const dati = sezioneVm.dati
                    if (dati === null)
                        return ""
                    if (dati.spazio_libero_byte === null)
                        return qsTr("Spazio libero: sconosciuto")
                    const spazio = pagina.gib(dati.spazio_libero_byte)
                    return dati.mancanti.includes("spazio")
                        ? qsTr("Spazio libero: %1. Servono almeno 32 GiB nella cartella HOME.").arg(spazio)
                        : qsTr("Spazio libero: %1").arg(spazio)
                }
            }
            Etichetta {
                objectName: "programmiVm"
                text: sezioneVm.dati === null ? "" : ["winboat", "podman", "podman_compose", "freerdp"]
                    .map(nome => qsTr("%1: %2").arg(pagina.requisitiVm[nome])
                        .arg(sezioneVm.dati.programmi[nome] ? qsTr("presente") : qsTr("assente"))).join("\n")
            }
        }
        Etichetta { text: qsTr("Windows e la licenza non sono inclusi.") }

        Kirigami.Heading { text: qsTr("Componenti di Microsoft per Wine"); level: 2 }
        Etichetta {
            objectName: "notaComponentiWine"
            text: qsTr("Questi componenti valgono solo per Wine di sistema, non per Bottles.")
        }
        Etichetta {
            objectName: "wineAssenteComponenti"
            visible: pagina.statoAppNoto && !pagina.wineSistema
            text: qsTr("Wine di sistema non è installato: i componenti non si possono installare.")
        }
        Messaggio { id: erroreComponenti; objectName: "erroreComponenti" }
        Messaggio { id: avvisoComponenti; objectName: "avvisoComponenti"; type: Kirigami.MessageType.Warning }
        Messaggio { id: esitoComponenti; objectName: "esitoComponenti"; type: Kirigami.MessageType.Positive }

        Repeater {
            model: pagina.componenti === null ? [] : pagina.componenti.componenti

            ColumnLayout {
                id: rigaComponente
                required property var modelData
                Layout.fillWidth: true

                Etichetta {
                    objectName: "componente-" + rigaComponente.modelData.nome
                    text: {
                        const componente = rigaComponente.modelData
                        const righe = [
                            componente.titolo,
                            componente.scopo,
                            qsTr("circa %1 MB").arg(componente.dimensione_mb)
                        ]
                        if (componente.nota)
                            righe.push(componente.nota)
                        return righe.join("\n")
                    }
                }
                RowLayout {
                    Controls.Button {
                        objectName: "licenza-" + rigaComponente.modelData.nome
                        text: qsTr("Leggi la licenza")
                        Accessible.name: qsTr("Leggi la licenza: %1").arg(rigaComponente.modelData.titolo || rigaComponente.modelData.nome)
                        enabled: pagina.disponibile && pagina.wineSistema
                            && typeof rigaComponente.modelData.licenza === "string"
                            && rigaComponente.modelData.licenza.startsWith("https://")
                        onClicked: {
                            const indirizzo = rigaComponente.modelData.licenza
                            if (typeof indirizzo === "string" && indirizzo.startsWith("https://"))
                                Qt.openUrlExternally(indirizzo)
                        }
                    }
                    Controls.Button {
                        objectName: "installa-componente-" + rigaComponente.modelData.nome
                        text: qsTr("Installa")
                        Accessible.name: qsTr("Installa %1").arg(rigaComponente.modelData.titolo || rigaComponente.modelData.nome)
                        enabled: pagina.disponibile && pagina.wineSistema
                        onClicked: {
                            confermaComponente.componente = rigaComponente.modelData
                            accettoLicenza.checked = false
                            confermaComponente.open()
                        }
                    }
                }
            }
        }

        Kirigami.Heading { text: qsTr("Programmi conosciuti"); level: 2 }

        Messaggio { id: erroreElenco; objectName: "erroreElenco" }

        Controls.TextField {
            id: campoRicerca
            objectName: "cercaProgramma"
            Layout.fillWidth: true
            placeholderText: qsTr("Cerca un programma")
            Accessible.name: placeholderText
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
                    objectName: "protondb-" + riga.modelData.nome
                    text: qsTr("Cerca su ProtonDB")
                    Accessible.name: qsTr("Cerca su ProtonDB: %1").arg(riga.modelData.nome)
                    visible: typeof riga.modelData.protondb === "string"
                        && riga.modelData.protondb.startsWith("https://www.protondb.com/")
                    onClicked: Qt.openUrlExternally(riga.modelData.protondb)
                }
            }
        }
    }
}
