import QtQuick
import org.kde.kirigami as Kirigami

// Qt può restituire il focus alla pagina Sistema anche quando è nascosta.
Kirigami.PromptDialog {
    property Item precedente: null

    onAboutToShow: {
        const finestra = parent ? parent.Window.window : null
        precedente = finestra ? finestra.activeFocusItem : null
    }

    onClosed: {
        if (precedente && precedente.visible)
            precedente.forceActiveFocus(Qt.PopupFocusReason)
        precedente = null
    }
}
