import QtQuick
import org.kde.kirigami as Kirigami
import Tumas.Benvenuto 1.0

Kirigami.ApplicationWindow {
    id: finestra

    title: qsTr("Benvenuto in Tumas OS")
    width: 720
    height: 520
    minimumWidth: 480
    minimumHeight: 360
    visible: true

    ComandoTumas { id: comandoTumas }

    pageStack.defaultColumnWidth: finestra.width
    pageStack.globalToolBar.showNavigationButtons: Kirigami.ApplicationHeaderStyle.NoNavigationButtons
    pageStack.initialPage: PaginaIniziale {
        onAvantiRichiesto: {
            if (finestra.pageStack.depth === 1)
                finestra.pageStack.push(aspetto, {})
            else
                finestra.pageStack.goForward()
        }
    }

    Connections {
        target: finestra.pageStack

        function onCurrentItemChanged() {
            if (finestra.pageStack.currentItem === aspetto)
                aspetto.letturaRichiesta = true
        }
    }

    Item {
        visible: false

        PaginaAspetto {
            id: aspetto
            comando: comandoTumas
            onIndietroRichiesto: finestra.pageStack.pop()
            // T-024: qui si aprirà App consigliate, senza segnare la procedura come completata.
            onProseguiRichiesto: Qt.quit()
        }
    }
}
