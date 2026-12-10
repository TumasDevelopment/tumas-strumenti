#include "statobenvenuto.h"

#include <QDir>
#include <QFileInfo>
#include <QProcess>
#include <QSaveFile>
#include <QStandardPaths>

StatoBenvenuto::StatoBenvenuto(QObject *genitore)
    : StatoBenvenuto(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation), genitore)
{
}

StatoBenvenuto::StatoBenvenuto(const QString &cartellaConfigurazione, QObject *genitore)
    : QObject(genitore), cartellaConfigurazione_(cartellaConfigurazione)
{
}

QString StatoBenvenuto::percorsoFile() const
{
    return QDir(cartellaConfigurazione_).filePath(QStringLiteral("tumas/benvenuto-fatto"));
}

bool StatoBenvenuto::proceduraFatta() const
{
    return QFileInfo(percorsoFile()).isFile();
}

bool StatoBenvenuto::deveEseguire(const QString &utente, bool sempre) const
{
    return utente != QStringLiteral("plasma-setup") && (sempre || !proceduraFatta());
}

bool StatoBenvenuto::segnaFatta()
{
    const QString percorso = percorsoFile();
    if (!QDir().mkpath(QFileInfo(percorso).path())) {
        return false;
    }

    QSaveFile file(percorso);
    const QByteArray contenuto = QByteArrayLiteral("fatto\n");
    if (!file.open(QIODevice::WriteOnly) || file.write(contenuto) != contenuto.size() || !file.commit()) {
        return false;
    }

    const QFileInfo risultato(percorso);
    return risultato.isFile() && risultato.isWritable();
}

bool StatoBenvenuto::apriCenter()
{
    return QProcess::startDetached(QStringLiteral("tumas-center"), {});
}
