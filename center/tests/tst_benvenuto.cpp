#include "statobenvenuto.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QTemporaryDir>
#include <QtTest>

class TestBenvenuto : public QObject
{
    Q_OBJECT

private slots:
    void fileAssente()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        StatoBenvenuto stato(cartella.path());
        QVERIFY(!stato.proceduraFatta());
        QVERIFY(stato.deveEseguire("mario", false));
    }

    void creaFile()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        StatoBenvenuto stato(cartella.path());
        QVERIFY(!QDir(cartella.filePath("tumas")).exists());
        QVERIFY(stato.segnaFatta());
        QVERIFY(QFileInfo(cartella.filePath("tumas/benvenuto-fatto")).isFile());
        QVERIFY(stato.proceduraFatta());
        QVERIFY(!stato.deveEseguire("mario", false));
    }

    void avvioForzato()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        StatoBenvenuto stato(cartella.path());
        QVERIFY(stato.segnaFatta());
        QVERIFY(stato.deveEseguire("mario", true));
    }

    void sessionePlasmaSetup()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        StatoBenvenuto stato(cartella.path());
        QVERIFY(!stato.deveEseguire("plasma-setup", false));
        QVERIFY(!stato.deveEseguire("plasma-setup", true));
        QVERIFY(stato.segnaFatta());
        QVERIFY(!stato.deveEseguire("plasma-setup", false));
        QVERIFY(!stato.deveEseguire("plasma-setup", true));
    }

    void percorsoFile()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        StatoBenvenuto stato(cartella.path());
        QCOMPARE(stato.percorsoFile(), cartella.filePath("tumas/benvenuto-fatto"));
    }

    void cartellaAlPostoDelFile()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        StatoBenvenuto stato(cartella.path());
        QVERIFY(QDir().mkpath(stato.percorsoFile()));
        QVERIFY(!stato.proceduraFatta());
        QVERIFY(!stato.segnaFatta());
    }

    void sovrascriveFile()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        StatoBenvenuto stato(cartella.path());
        QVERIFY(stato.segnaFatta());

        QFile file(stato.percorsoFile());
        QVERIFY(file.open(QIODevice::WriteOnly));
        const QByteArray contenutoPrecedente = QByteArrayLiteral("contenuto precedente\n");
        QCOMPARE(file.write(contenutoPrecedente), contenutoPrecedente.size());
        file.close();

        QVERIFY(stato.segnaFatta());
        QVERIFY(QFileInfo(file.fileName()).isFile());
        QVERIFY(file.open(QIODevice::ReadOnly));
        QCOMPARE(file.readAll(), QByteArrayLiteral("fatto\n"));
    }

    void creaCartelleAnnidate()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        const QString base = cartella.filePath("profilo/configurazione");
        StatoBenvenuto stato(base);
        QVERIFY(!QDir(base).exists());
        QVERIFY(stato.segnaFatta());
        QVERIFY(QFileInfo(cartella.filePath("profilo/configurazione/tumas/benvenuto-fatto")).isFile());
    }
};

QTEST_GUILESS_MAIN(TestBenvenuto)
#include "tst_benvenuto.moc"
