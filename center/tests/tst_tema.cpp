#include "comandotumas.h"
#include "modelli.h"

#include <QFile>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QtTest>

class TestTema : public QObject
{
    Q_OBJECT

    QTemporaryDir directory_;
    QString argomenti_;

    static bool scriviFile(const QString &percorso, const QByteArray &contenuto)
    {
        QFile file(percorso);
        return file.open(QIODevice::WriteOnly | QIODevice::Truncate)
            && file.write(contenuto) == contenuto.size();
    }

private slots:
    void initTestCase()
    {
        QVERIFY(directory_.isValid());
        const auto programma = directory_.filePath("comando-finto");
        argomenti_ = directory_.filePath("argomenti");
        QVERIFY(scriviFile(programma, R"(#!/bin/sh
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
        QVERIFY(QFile::setPermissions(programma, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma));
        qputenv("TUMAS_ARGOMENTI", QFile::encodeName(argomenti_));
        qunsetenv("TUMAS_ATTESA");
        qunsetenv("TUMAS_STDOUT");
        qunsetenv("TUMAS_STDERR");
        qunsetenv("TUMAS_USCITA");
    }

    void elencoValido_data()
    {
        QTest::addColumn<QString>("testo");
        QTest::newRow("due-palette") << QString("tumas-it: chiara e scura\nsolarized: chiara e scura");
        QTest::newRow("righe-vuote") << QString("\ntumas-it: chiara e scura\n   \n\nsolarized: chiara e scura\n");
        QTest::newRow("bordi-e-crlf") << QString("  tumas-it  : chiara e scura\r\n\tsolarized  : modi: chiara e scura\r\n");
    }

    void elencoValido()
    {
        QFETCH(QString, testo);
        ElencoPalette palette;
        QVERIFY(palette.leggi(testo));
        QCOMPARE(palette.nomi(), (QStringList{"tumas-it", "solarized"}));
        QVERIFY(palette.errore().isEmpty());
    }

    void elencoNonValido_data()
    {
        QTest::addColumn<QString>("testo");
        QTest::addColumn<QString>("errore");
        QTest::newRow("senza-due-punti") << QString("solarized: chiara e scura\n\nsolarized")
            << QString("Elenco delle palette non valido alla riga 3.");
        QTest::newRow("nome-vuoto") << QString(" \n  : chiara e scura")
            << QString("Elenco delle palette non valido alla riga 2.");
        QTest::newRow("testo-vuoto") << QString()
            << QString("Elenco delle palette non valido: nessuna palette.");
        QTest::newRow("solo-righe-vuote") << QString("\n \r\n\t\n")
            << QString("Elenco delle palette non valido: nessuna palette.");
    }

    void elencoNonValido()
    {
        QFETCH(QString, testo);
        QFETCH(QString, errore);
        ElencoPalette palette;
        QVERIFY(palette.leggi("tumas-it: chiara e scura"));
        QVERIFY(!palette.leggi(testo));
        QCOMPARE(palette.errore(), errore);
        QCOMPARE(palette.nomi(), (QStringList{"tumas-it"}));
        QVERIFY(palette.leggi("tumas-org: chiara e scura"));
        QCOMPARE(palette.nomi(), (QStringList{"tumas-org"}));
        QVERIFY(palette.errore().isEmpty());
    }

    void nomeLeggibile_data()
    {
        QTest::addColumn<QString>("nome");
        QTest::addColumn<QString>("atteso");
        QTest::newRow("tumas-it") << QString("tumas-it") << QString("Tumas IT");
        QTest::newRow("solarized") << QString("solarized") << QString("Solarized");
        QTest::newRow("tumas-development") << QString("tumas-development") << QString("Tumas Development");
        QTest::newRow("tumas-foundation") << QString("tumas-foundation") << QString("Tumas Foundation");
        QTest::newRow("it-misto") << QString("tumas-iT") << QString("Tumas IT");
        QTest::newRow("vuoto") << QString("") << QString("");
    }

    void nomeLeggibile()
    {
        QFETCH(QString, nome);
        QFETCH(QString, atteso);
        const ElencoPalette palette;
        QCOMPARE(palette.nomeLeggibile(nome), atteso);
    }

    void argomentiSeparati_data()
    {
        QTest::addColumn<QStringList>("argomenti");
        QTest::addColumn<QByteArray>("attesi");
        QTest::newRow("set") << QStringList{"theme", "set", "tumas-it", "chiaro"}
            << QByteArray("theme\nset\ntumas-it\nchiaro\n--fine--\n");
        QTest::newRow("avvio") << QStringList{"theme", "avvio", "solarized", "scuro"}
            << QByteArray("theme\navvio\nsolarized\nscuro\n--fine--\n");
        QTest::newRow("palette-con-separatori") << QStringList{"theme", "set", "a b;c", "auto"}
            << QByteArray("theme\nset\na b;c\nauto\n--fine--\n");
    }

    void argomentiSeparati()
    {
        QFETCH(QStringList, argomenti);
        QFETCH(QByteArray, attesi);
        QVERIFY(scriviFile(argomenti_, {}));
        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        comando.esegui(argomenti);
        QTRY_COMPARE_WITH_TIMEOUT(finito.size(), 1, 5000);
        QCOMPARE(finito.first().at(0).toInt(), 0);
        QFile file(argomenti_);
        QVERIFY(file.open(QIODevice::ReadOnly));
        QCOMPARE(file.readAll(), attesi);
    }
};

QTEST_GUILESS_MAIN(TestTema)
#include "tst_tema.moc"
