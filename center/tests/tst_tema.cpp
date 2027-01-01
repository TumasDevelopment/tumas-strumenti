#include "comandotumas.h"
#include "modelli.h"

#include <QAccessible>
#include <QFile>
#include <QQmlApplicationEngine>
#include <QQuickItem>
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

    static QQuickItem *cercaControllo(QQuickItem *radice, const QString &nome)
    {
        if (radice->objectName() == nome) {
            return radice;
        }
        for (auto *figlio : radice->childItems()) {
            if (auto *controllo = cercaControllo(figlio, nome)) {
                return controllo;
            }
        }
        return nullptr;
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
        QTest::newRow("tumas-contrasto") << QString("tumas-contrasto") << QString("Tumas Alto Contrasto");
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
        QTest::newRow("set") << QStringList{"theme", "set", "tumas-it", "light"}
            << QByteArray("theme\nset\ntumas-it\nlight\n--fine--\n");
        QTest::newRow("boot") << QStringList{"theme", "boot", "solarized", "dark"}
            << QByteArray("theme\nboot\nsolarized\ndark\n--fine--\n");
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

    void aspettoRiservaAltoContrastoAlDesktop()
    {
        const auto elenco = directory_.filePath("elenco-palette");
        QVERIFY(scriviFile(elenco,
            "tumas-it: chiara e scura\nsolarized: chiara e scura\n"
            "tumas-net: chiara e scura\ntumas-org: chiara e scura\n"
            "tumas-contrasto: chiara e scura\n"));
        QVERIFY(scriviFile(argomenti_, {}));
        qputenv("TUMAS_STDOUT", QFile::encodeName(elenco));

        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        qmlRegisterType<ElencoPalette>("Tumas.Center", 1, 0, "ElencoPalette");
        QQmlApplicationEngine motore;
        motore.setInitialProperties({{"comando", QVariant::fromValue(&comando)}, {"letturaRichiesta", true}});
        motore.load(QUrl(QStringLiteral("qrc:/PaginaAspetto.qml")));
        QCOMPARE(motore.rootObjects().size(), 1);
        QTRY_COMPARE_WITH_TIMEOUT(finito.size(), 1, 5000);
        qunsetenv("TUMAS_STDOUT");
        QCOMPARE(finito.first().at(0).toInt(), 0);

        auto *pagina = qobject_cast<QQuickItem *>(motore.rootObjects().constFirst());
        QVERIFY(pagina);
        auto *esistente = cercaControllo(pagina, "palette-tumas-it");
        auto *contrasto = cercaControllo(pagina, "palette-tumas-contrasto");
        auto *avvioChiaro = cercaControllo(pagina, "avvioChiaro");
        auto *avvioScuro = cercaControllo(pagina, "avvioScuro");
        QVERIFY(esistente);
        QVERIFY(contrasto);
        QVERIFY(avvioChiaro);
        QVERIFY(avvioScuro);
        QCOMPARE(contrasto->property("text").toString(), QStringLiteral("Tumas Alto Contrasto"));

        QVERIFY(QMetaObject::invokeMethod(esistente, "clicked"));
        QVERIFY(avvioChiaro->isEnabled());
        QVERIFY(avvioScuro->isEnabled());

        QVERIFY(QMetaObject::invokeMethod(contrasto, "clicked"));
        QCOMPARE(pagina->property("paletteScelta").toString(), QStringLiteral("tumas-contrasto"));
        QVERIFY(!avvioChiaro->isEnabled());
        QVERIFY(!avvioScuro->isEnabled());
        for (const auto *nome : {"desktopChiaro", "desktopScuro", "desktopAutomatico"}) {
            auto *pulsante = cercaControllo(pagina, nome);
            QVERIFY2(pulsante && pulsante->isEnabled(), nome);
        }

        QSignalSpy attivita(&comando, &ComandoTumas::occupatoCambiato);
        for (const auto *variante : {"light", "dark"}) {
            QVERIFY(QMetaObject::invokeMethod(pagina, "esegui",
                Q_ARG(QVariant, QVariant("boot")), Q_ARG(QVariant, QVariant(variante))));
            QVERIFY(attivita.isEmpty());
        }
        QFile file(argomenti_);
        QVERIFY(file.open(QIODevice::ReadOnly));
        QCOMPARE(file.readAll(), QByteArray("theme\nlist\n--fine--\n"));

        QVERIFY(QMetaObject::invokeMethod(esistente, "clicked"));
        QCOMPARE(pagina->property("paletteScelta").toString(), QStringLiteral("tumas-it"));
        QVERIFY(avvioChiaro->isEnabled());
        QVERIFY(avvioScuro->isEnabled());

        const struct {
            const char *oggetto;
            const char *testo;
            const char *nomeAccessibile;
        } pulsanti[] = {
            {"desktopChiaro", "Chiaro", "Chiaro per il desktop"},
            {"desktopScuro", "Scuro", "Scuro per il desktop"},
            {"desktopAutomatico", "Automatico", "Automatico per il desktop"},
            {"avvioChiaro", "Chiaro", "Chiaro per l'avvio e l'accesso"},
            {"avvioScuro", "Scuro", "Scuro per l'avvio e l'accesso"},
        };
        for (const auto &atteso : pulsanti) {
            auto *pulsante = cercaControllo(pagina, QString::fromUtf8(atteso.oggetto));
            QVERIFY2(pulsante, atteso.oggetto);
            auto *interfaccia = QAccessible::queryAccessibleInterface(pulsante);
            QVERIFY2(interfaccia, atteso.oggetto);
            QCOMPARE(interfaccia->text(QAccessible::Name), QString::fromUtf8(atteso.nomeAccessibile));
            QCOMPARE(pulsante->property("text").toString(), QString::fromUtf8(atteso.testo));
        }
    }
};

QTEST_MAIN(TestTema)
#include "tst_tema.moc"
