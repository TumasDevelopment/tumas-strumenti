#include "comandotumas.h"

#include <QFile>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QtTest>

class TestComandoTumas : public QObject
{
    Q_OBJECT

    QTemporaryDir directory_;
    QString programma_;
    QString argomenti_;

    static bool scriviFile(const QString &percorso, const QByteArray &contenuto)
    {
        QFile file(percorso);
        return file.open(QIODevice::WriteOnly | QIODevice::Truncate)
            && file.write(contenuto) == contenuto.size();
    }

    QByteArray leggiArgomenti() const
    {
        QFile file(argomenti_);
        return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
    }

private slots:
    void initTestCase()
    {
        QVERIFY(directory_.isValid());
        programma_ = directory_.filePath("comando-finto");
        argomenti_ = directory_.filePath("argomenti");
        QVERIFY(scriviFile(programma_, R"(#!/bin/sh
if [ -n "$TUMAS_ARGOMENTI" ]; then
  printf '%s\n' "$@" >> "$TUMAS_ARGOMENTI"
  printf '%s\n' '--fine--' >> "$TUMAS_ARGOMENTI"
fi
if [ -n "$TUMAS_ATTESA" ]; then
  exec sleep "$TUMAS_ATTESA"
fi
if [ -n "$TUMAS_STDOUT" ]; then cat "$TUMAS_STDOUT"; fi
if [ -n "$TUMAS_STDERR" ]; then cat "$TUMAS_STDERR" >&2; fi
if [ -n "$TUMAS_USCITA" ]; then exit "$TUMAS_USCITA"; fi
exit 0
)"));
        QVERIFY(QFile::setPermissions(programma_, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
    }

    void init()
    {
        QVERIFY(scriviFile(argomenti_, {}));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma_));
        qputenv("TUMAS_ARGOMENTI", QFile::encodeName(argomenti_));
        qunsetenv("TUMAS_ATTESA");
        qunsetenv("TUMAS_STDOUT");
        qunsetenv("TUMAS_STDERR");
        qunsetenv("TUMAS_USCITA");
    }

    void esecuzioneRiuscita()
    {
        const QString percorso = directory_.filePath("stdout");
        const QString testo = QStringLiteral("Versione già avviata\n");
        QVERIFY(scriviFile(percorso, testo.toUtf8()));
        qputenv("TUMAS_STDOUT", QFile::encodeName(percorso));
        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        QSignalSpy occupato(&comando, &ComandoTumas::occupatoCambiato);
        comando.esegui({"status", "--json"}, 5000);
        QVERIFY(comando.occupato());
        QTRY_COMPARE_WITH_TIMEOUT(finito.size(), 1, 5000);
        QVERIFY(!comando.occupato());
        QCOMPARE(occupato.size(), 2);
        QCOMPARE(finito.first(), (QVariantList{0, testo, QString()}));
        QCOMPARE(leggiArgomenti(), "status\n--json\n--fine--\n");
    }

    void esito_data()
    {
        QTest::addColumn<int>("codice");
        QTest::addColumn<QString>("errore");
        QTest::newRow("codice-42") << 42 << QString();
        QTest::newRow("stderr-codice-0") << 0 << QStringLiteral("Già aggiornato\n");
        QTest::newRow("stderr-codice-3") << 3 << QStringLiteral("Operazione non riuscita\n");
    }

    void esito()
    {
        QFETCH(int, codice);
        QFETCH(QString, errore);
        qputenv("TUMAS_USCITA", QByteArray::number(codice));
        const QString percorso = directory_.filePath("stderr");
        QVERIFY(scriviFile(percorso, errore.toUtf8()));
        qputenv("TUMAS_STDERR", QFile::encodeName(percorso));
        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        comando.esegui({"status", "--json"});
        QTRY_COMPARE_WITH_TIMEOUT(finito.size(), 1, 5000);
        QCOMPARE(finito.first(), (QVariantList{codice, QString(), errore}));
    }

    void programmaIneseguibile_data()
    {
        QTest::addColumn<bool>("esiste");
        QTest::newRow("inesistente") << false;
        QTest::newRow("senza-permesso") << true;
    }

    void programmaIneseguibile()
    {
        QFETCH(bool, esiste);
        const QString percorso = directory_.filePath(esiste ? "non-eseguibile" : "inesistente");
        if (esiste)
            QVERIFY(scriviFile(percorso, "#!/bin/sh\nexit 0\n"));
        ComandoTumas comando;
        qputenv("TUMAS_COMANDO", QFile::encodeName(percorso));
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        QSignalSpy fallito(&comando, &ComandoTumas::fallito);
        comando.esegui({"status"});
        QTRY_COMPARE_WITH_TIMEOUT(fallito.size(), 1, 5000);
        QCOMPARE(fallito.first().at(0).toString(), QString("Comando non trovato: %1.").arg(percorso));
        QVERIFY(finito.isEmpty());
        QVERIFY(!comando.occupato());
    }

    void tempoScaduto()
    {
        qputenv("TUMAS_ATTESA", "5");
        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        QSignalSpy fallito(&comando, &ComandoTumas::fallito);
        comando.esegui({"status"}, 300);
        QTRY_COMPARE_WITH_TIMEOUT(fallito.size(), 1, 3000);
        QCOMPARE(fallito.first().at(0).toString(),
                 QString("Tempo scaduto: il comando non ha finito in tempo."));
        QVERIFY(finito.isEmpty());
        QVERIFY(!comando.occupato());
    }

    void unComandoAllaVolta()
    {
        qputenv("TUMAS_ATTESA", "1");
        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        comando.esegui({"status", "--json"});
        comando.esegui({"theme", "list"});
        QTRY_COMPARE_WITH_TIMEOUT(finito.size(), 1, 5000);
        QCOMPARE(leggiArgomenti(), "status\n--json\n--fine--\n");
    }

    void argomentiSeparati()
    {
        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        comando.esegui({"theme", "set", "tumas-it", "light", "a b;c"});
        QTRY_COMPARE_WITH_TIMEOUT(finito.size(), 1, 5000);
        QCOMPARE(leggiArgomenti(), "theme\nset\ntumas-it\nlight\na b;c\n--fine--\n");
    }

    void tempiPredefiniti()
    {
        ComandoTumas comando;
        QCOMPARE(comando.timeoutBreve(), 15000);
        QCOMPARE(comando.timeoutLungo(), 120000);
        QCOMPARE(comando.timeoutOperazione(), 3900000);
    }

    void operazioneInCorso_data()
    {
        QTest::addColumn<int>("timeout");
        QTest::addColumn<bool>("avvioFallito");
        ComandoTumas comando;
        QTest::newRow("lungo") << comando.timeoutLungo() << false;
        QTest::newRow("operazione") << comando.timeoutOperazione() << false;
        QTest::newRow("oltre-soglia") << comando.timeoutOperazione() + 1 << false;
        QTest::newRow("avvio-fallito") << comando.timeoutOperazione() << true;
    }

    void operazioneInCorso()
    {
        QFETCH(int, timeout);
        QFETCH(bool, avvioFallito);
        if (avvioFallito)
            qputenv("TUMAS_COMANDO", QFile::encodeName(directory_.filePath("inesistente")));

        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        QSignalSpy fallito(&comando, &ComandoTumas::fallito);
        connect(&comando, &ComandoTumas::finito, this, [&comando] {
            QVERIFY(!comando.operazioneInCorso());
        });
        connect(&comando, &ComandoTumas::fallito, this, [&comando] {
            QVERIFY(!comando.operazioneInCorso());
        });

        QVERIFY(!comando.operazioneInCorso());
        comando.esegui({"status"}, timeout);
        QCOMPARE(comando.operazioneInCorso(), timeout != comando.timeoutLungo());
        QTRY_COMPARE(finito.size(), avvioFallito ? 0 : 1);
        QTRY_COMPARE(fallito.size(), avvioFallito ? 1 : 0);
    }
};

QTEST_GUILESS_MAIN(TestComandoTumas)
#include "tst_comandotumas.moc"
