#include "tastoinvio.h"

#include <QKeyEvent>
#include <QQuickItem>
#include <QQuickWindow>

bool TastoInvio::eventFilter(QObject *oggetto, QEvent *evento)
{
    if (evento->type() != QEvent::KeyPress) {
        return false;
    }
    auto *finestra = qobject_cast<QQuickWindow *>(oggetto);
    if (!finestra) {
        return false;
    }

    auto *tasto = static_cast<QKeyEvent *>(evento);
    if ((tasto->key() != Qt::Key_Return && tasto->key() != Qt::Key_Enter)
        || (tasto->modifiers() & ~Qt::KeypadModifier)) {
        return false;
    }

    auto *elemento = finestra->activeFocusItem();
    if (!elemento || !elemento->isEnabled() || !elemento->inherits("QQuickButton")) {
        return false;
    }

    // Consuma anche le ripetizioni per evitare di attivare il pulsante successivo.
    if (!tasto->isAutoRepeat()) {
        QMetaObject::invokeMethod(elemento, "click");
    }
    return true;
}
