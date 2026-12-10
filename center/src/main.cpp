#include "comandotumas.h"
#include "modelli.h"

#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QtQml/qqml.h>

int main(int argc, char *argv[])
{
    QGuiApplication applicazione(argc, argv);
    qmlRegisterType<ComandoTumas>("Tumas.Center", 1, 0, "ComandoTumas");
    qmlRegisterType<StatoSistema>("Tumas.Center", 1, 0, "StatoSistema");
    qmlRegisterType<ElencoPalette>("Tumas.Center", 1, 0, "ElencoPalette");
    qmlRegisterType<ElencoApplicazioni>("Tumas.Center", 1, 0, "ElencoApplicazioni");

    QQmlApplicationEngine motore;
    motore.load(QUrl(QStringLiteral("qrc:/Main.qml")));
    if (motore.rootObjects().isEmpty()) {
        return 1;
    }
    return applicazione.exec();
}
