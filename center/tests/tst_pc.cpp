#include "comandotumas.h"

#include <QFile>
#include <QQuickItem>
#include <QQuickView>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QtTest>

namespace {
const QByteArray hardwareValido = R"({
    "sistema":"Tumas OS", "versione":"0.5.7", "kernel":"6.17.1",
    "processore":"Processore di esempio", "processori_logici":12,
    "ram_byte":17179869184, "uefi":true, "secure_boot":"attivo", "tpm":true,
    "virtuale":"nessuna",
    "dispositivi":[{"tipo":"Scheda grafica","nome":"Scheda di esempio","pci":"1002:1638","driver":"amdgpu"}],
    "avvisi":["Primo avviso","Secondo avviso"]
})";
const QByteArray hardwareParziale = R"({
    "sistema":null, "versione":null, "kernel":null, "processore":null,
    "processori_logici":null, "ram_byte":null, "uefi":false, "secure_boot":"sconosciuto",
    "tpm":false, "virtuale":null, "dispositivi":null, "avvisi":[]
})";
const QByteArray argomentiHardware = "hardware\n--json\n--fine--\n";
const QByteArray argomentiReport = "report\n--fine--\n";

QQuickItem *cercaControllo(QQuickItem *radice, const QString &valore, const char *proprieta = "objectName")
{
    if (radice->property(proprieta).toString() == valore)
        return radice;
    for (auto *figlio : radice->childItems()) {
        if (auto *controllo = cercaControllo(figlio, valore, proprieta))
            return controllo;
    }
    return nullptr;
}

QString testo(QQuickItem *radice, const QString &nome)
{
    auto *controllo = cercaControllo(radice, nome);
    return controllo && controllo->isVisible() ? controllo->property("text").toString() : QString();
}

struct Vista {
    ComandoTumas comando;
    QSignalSpy finito{&comando, &ComandoTumas::finito};
    QQuickView finestra;

    QQuickItem *apri()
    {
        finestra.resize(800, 600);
        finestra.setResizeMode(QQuickView::SizeRootObjectToView);
        finestra.setInitialProperties({{"comando", QVariant::fromValue(&comando)}, {"letturaRichiesta", true}});
        finestra.setSource(QUrl(QStringLiteral("qrc:/PaginaPc.qml")));
        if (finestra.status() != QQuickView::Ready)
            return nullptr;
        finestra.show();
        return finestra.rootObject();
    }
};
}

class TestPc : public QObject
{
    Q_OBJECT

    QTemporaryDir directory_;

    bool scriviFile(const QString &nome, const QByteArray &contenuto) const
    {
        QFile file(directory_.filePath(nome));
        return file.open(QIODevice::WriteOnly | QIODevice::Truncate)
            && file.write(contenuto) == contenuto.size();
    }

    QByteArray argomenti() const
    {
        QFile file(directory_.filePath("argomenti"));
        return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
    }

private slots:
    void initTestCase()
    {
        QVERIFY(directory_.isValid());
        QVERIFY(scriviFile("comando-finto", R"(#!/bin/sh
cd "$TUMAS_PC_PROVA" || exit 98
printf '%s\n' "$@" '--fine--' >> argomenti
case "$#:$*" in
    "2:hardware --json"|"1:report") ;;
    *) exit 99 ;;
esac
cat stdout
cat stderr >&2
read -r codice < codice
exit "$codice"
)"));
        const auto programma = directory_.filePath("comando-finto");
        QVERIFY(QFile::setPermissions(programma, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma));
        qputenv("TUMAS_PC_PROVA", QFile::encodeName(directory_.path()));
    }

    void init()
    {
        QVERIFY(scriviFile("argomenti", {}));
        QVERIFY(scriviFile("stderr", {}));
        QVERIFY(scriviFile("stdout", hardwareValido));
        QVERIFY(scriviFile("codice", "0\n"));
    }

    void datiCompleti()
    {
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 1);
        QCOMPARE(argomenti(), argomentiHardware);
        QCOMPARE(testo(pagina, "pcSistema"), QString("Sistema: Tumas OS"));
        QCOMPARE(testo(pagina, "pcVersione"), QString("Versione: 0.5.7"));
        QCOMPARE(testo(pagina, "pcKernel"), QString("Kernel: 6.17.1"));
        QCOMPARE(testo(pagina, "pcProcessore"), QString("Processore: Processore di esempio"));
        QCOMPARE(testo(pagina, "pcProcessoriLogici"), QString("Processori logici: 12"));
        QCOMPARE(testo(pagina, "pcMemoria"), QString("Memoria: 16,0 GiB"));
        QCOMPARE(testo(pagina, "pcAvvio"), QString("Avvio: UEFI"));
        QCOMPARE(testo(pagina, "pcSecureBoot"), QString("Secure Boot: attivo"));
        QCOMPARE(testo(pagina, "pcTpm"), QString("TPM: presente"));
        QCOMPARE(testo(pagina, "pcVirtuale"), QString("Macchina virtuale: nessuna"));
        auto *avvisi = cercaControllo(pagina, "sezioneAvvisi");
        QVERIFY(avvisi && avvisi->isVisible());
        for (const auto *riga : {"Primo avviso", "Secondo avviso"}) {
            auto *avviso = cercaControllo(avvisi, riga, "text");
            QVERIFY(avviso && avviso->isVisible());
        }
        for (const auto *riga : {"Scheda grafica", "Scheda di esempio", "Driver: amdgpu"}) {
            auto *etichetta = cercaControllo(pagina, riga, "text");
            QVERIFY(etichetta && etichetta->isVisible());
        }
        QVERIFY(testo(pagina, "dispositiviVuoti").isEmpty());
    }

    void datiMancanti()
    {
        QVERIFY(scriviFile("stdout", hardwareParziale));
        QVERIFY(scriviFile("stderr", "Dati mancanti.\n"));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 1);
        QCOMPARE(vista.finito.first().at(0).toInt(), 0);
        QCOMPARE(testo(pagina, "pcSistema"), QString("Sistema: sconosciuto"));
        QCOMPARE(testo(pagina, "pcVersione"), QString("Versione: sconosciuto"));
        QCOMPARE(testo(pagina, "pcKernel"), QString("Kernel: sconosciuto"));
        QCOMPARE(testo(pagina, "pcProcessore"), QString("Processore: sconosciuto"));
        QCOMPARE(testo(pagina, "pcProcessoriLogici"), QString("Processori logici: sconosciuto"));
        QCOMPARE(testo(pagina, "pcMemoria"), QString("Memoria: sconosciuto"));
        QCOMPARE(testo(pagina, "pcAvvio"), QString("Avvio: BIOS"));
        QCOMPARE(testo(pagina, "pcSecureBoot"), QString("Secure Boot: sconosciuto"));
        QCOMPARE(testo(pagina, "pcTpm"), QString("TPM: assente"));
        QCOMPARE(testo(pagina, "pcVirtuale"), QString("Macchina virtuale: sconosciuto"));
        QCOMPARE(testo(pagina, "dispositiviVuoti"), QString("Dispositivi non rilevati."));
        QVERIFY(testo(pagina, "erroreHardware").isEmpty());
        auto *avvisi = cercaControllo(pagina, "sezioneAvvisi");
        QVERIFY(avvisi && !avvisi->isVisible());

        QByteArray hardwareSenzaDispositivi = hardwareParziale;
        QVERIFY(scriviFile("stdout", hardwareSenzaDispositivi.replace("\"dispositivi\":null", "\"dispositivi\":[]")));
        auto *aggiorna = cercaControllo(pagina, "aggiornaPc");
        QVERIFY(aggiorna && aggiorna->isEnabled());
        QVERIFY(QMetaObject::invokeMethod(aggiorna, "clicked"));
        QTRY_COMPARE(testo(pagina, "dispositiviVuoti"), QString("Nessun dispositivo trovato."));
        QCOMPARE(argomenti(), argomentiHardware.repeated(2));
    }

    void letturaFallita_data()
    {
        QTest::addColumn<QByteArray>("risposta");
        QTest::addColumn<QByteArray>("uscitaErrore");
        QTest::addColumn<QByteArray>("codice");
        QTest::addColumn<QString>("messaggio");
        QTest::newRow("stderr") << QByteArray() << QByteArray("Lettura fallita.\n")
                                << QByteArray("1\n") << QString("Lettura fallita.");
        QTest::newRow("codice") << QByteArray() << QByteArray()
                                << QByteArray("2\n") << QString("Operazione non riuscita (codice 2).");
        for (const auto *risposta : {"{", "[]", "null"}) {
            QTest::newRow(risposta) << QByteArray(risposta) << QByteArray()
                                   << QByteArray("0\n") << QString("Risposta di tumas non valida.");
        }
    }

    void letturaFallita()
    {
        QFETCH(QByteArray, risposta);
        QFETCH(QByteArray, uscitaErrore);
        QFETCH(QByteArray, codice);
        QFETCH(QString, messaggio);
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(testo(pagina, "pcSistema"), QString("Sistema: Tumas OS"));
        QVERIFY(scriviFile("stdout", risposta));
        QVERIFY(scriviFile("stderr", uscitaErrore));
        QVERIFY(scriviFile("codice", codice));
        auto *aggiorna = cercaControllo(pagina, "aggiornaPc");
        QVERIFY(aggiorna && aggiorna->isEnabled());
        QVERIFY(QMetaObject::invokeMethod(aggiorna, "clicked"));
        QTRY_COMPARE(testo(pagina, "erroreHardware"), messaggio);
        QCOMPARE(testo(pagina, "pcSistema"), QString("Sistema: Tumas OS"));
        QCOMPARE(testo(pagina, "pcMemoria"), QString("Memoria: 16,0 GiB"));
        QCOMPARE(argomenti(), argomentiHardware.repeated(2));
    }

    void rapporto()
    {
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 1);
        QCOMPARE(argomenti(), argomentiHardware);
        QVERIFY(testo(pagina, "rapportoInCorso").isEmpty());
        QVERIFY(testo(pagina, "esitoRapporto").isEmpty());

        const QString esito = QString::fromUtf8("  Report scritto in: /esempio/rapporto.txt\n"
            "Non è stato inviato nulla.\nRileggilo prima di condividerlo.");
        QVERIFY(scriviFile("stdout", esito.toUtf8() + " \n\t"));
        auto *crea = cercaControllo(pagina, "creaRapporto");
        auto *aggiorna = cercaControllo(pagina, "aggiornaPc");
        QVERIFY(crea && crea->isEnabled() && aggiorna && aggiorna->isEnabled());
        QVERIFY(QMetaObject::invokeMethod(crea, "clicked"));
        QVERIFY(vista.comando.operazioneInCorso());
        QVERIFY(!crea->isEnabled() && !aggiorna->isEnabled());
        QCOMPARE(testo(pagina, "rapportoInCorso"), QString::fromUtf8("Creazione del rapporto in corso…"));
        QTRY_COMPARE(testo(pagina, "esitoRapporto"), esito);
        QCOMPARE(argomenti(), argomentiHardware + argomentiReport);
        QVERIFY(testo(pagina, "rapportoInCorso").isEmpty());

        QVERIFY(scriviFile("stderr", "Creazione fallita.\n"));
        QVERIFY(scriviFile("codice", "1\n"));
        QVERIFY(crea->isEnabled());
        QVERIFY(QMetaObject::invokeMethod(crea, "clicked"));
        QVERIFY(testo(pagina, "esitoRapporto").isEmpty());
        QTRY_COMPARE(testo(pagina, "erroreRapporto"), QString("Creazione fallita."));
        QVERIFY(testo(pagina, "esitoRapporto").isEmpty());
        QVERIFY(testo(pagina, "erroreHardware").isEmpty());
        QCOMPARE(argomenti(), argomentiHardware + argomentiReport.repeated(2));
    }
};

QTEST_MAIN(TestPc)
#include "tst_pc.moc"
