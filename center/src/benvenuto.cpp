#include "comandotumas.h"
#include "modelli.h"
#include "statobenvenuto.h"

#include <QCommandLineParser>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QtQml/qqml.h>

int main(int argc, char *argv[])
{
    QGuiApplication applicazione(argc, argv);
    QCommandLineParser parser;
    parser.addHelpOption();
    parser.addOption({QStringLiteral("sempre"),
                      QObject::tr("Mostra la procedura anche se è già stata completata.")});
    parser.process(applicazione);

    StatoBenvenuto stato;
    const QString utente = qEnvironmentVariable("USER");
    if (!stato.deveEseguire(utente, parser.isSet("sempre"))) {
        return 0;
    }

    qmlRegisterType<AppConsigliate>("Tumas.Benvenuto", 1, 0, "AppConsigliate");
    qmlRegisterType<CodaInstallazioni>("Tumas.Benvenuto", 1, 0, "CodaInstallazioni");
    qmlRegisterType<ComandoTumas>("Tumas.Benvenuto", 1, 0, "ComandoTumas");
    qmlRegisterType<ElencoPalette>("Tumas.Benvenuto", 1, 0, "ElencoPalette");
    qmlRegisterType<StatoBenvenuto>("Tumas.Benvenuto", 1, 0, "StatoBenvenuto");

    QQmlApplicationEngine motore;
    motore.load(QUrl(QStringLiteral("qrc:/benvenuto/Main.qml")));
    if (motore.rootObjects().isEmpty()) {
        return 1;
    }
    return applicazione.exec();
}
