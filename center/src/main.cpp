#include "comandotumas.h"
#include "modelli.h"
#include "tastoinvio.h"

#include <QApplication>
#include <QQmlApplicationEngine>
#include <QQuickStyle>
#include <QtQml/qqml.h>

int main(int argc, char *argv[])
{
    QApplication applicazione(argc, argv);
    TastoInvio tastoInvio;
    applicazione.installEventFilter(&tastoInvio);
    QGuiApplication::setDesktopFileName(QStringLiteral("net.tumas.Center"));
    qmlRegisterType<ComandoTumas>("Tumas.Center", 1, 0, "ComandoTumas");
    qmlRegisterType<StatoSistema>("Tumas.Center", 1, 0, "StatoSistema");
    qmlRegisterType<ElencoPalette>("Tumas.Center", 1, 0, "ElencoPalette");
    qmlRegisterType<ElencoApplicazioni>("Tumas.Center", 1, 0, "ElencoApplicazioni");

    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE")) {
        QQuickStyle::setStyle(QStringLiteral("org.kde.desktop"));
    }

    QQmlApplicationEngine motore;
    motore.load(QUrl(QStringLiteral("qrc:/Main.qml")));
    if (motore.rootObjects().isEmpty()) {
        return 1;
    }
    return applicazione.exec();
}
