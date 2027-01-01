#include "comandotumas.h"
#include "modelli.h"

#include <QAccessible>
#include <QFile>
#include <QQmlApplicationEngine>
#include <QQuickItem>
#include <QScopeGuard>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QtTest>

namespace {
const QString intestazione = QStringLiteral("ID\tNome\tVersione\tOrigine\n");
const QString calcolatrice = QStringLiteral("org.gnome.Calculator\t Calcolatrice \t49.0\tflathub\n");
const QString editor = QStringLiteral("org.gnome.TextEditor\tEditor di testo\t\tflathub-beta\n");
const QVariantMap datiCalcolatrice{{"id", "org.gnome.Calculator"}, {"nome", " Calcolatrice "},
                                 {"versione", "49.0"}, {"origine", "flathub"}};
const QVariantMap datiEditor{{"id", "org.gnome.TextEditor"}, {"nome", "Editor di testo"},
                            {"versione", "sconosciuta"}, {"origine", "flathub-beta"}};
}

class TestApplicazioni : public QObject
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

    static void verificaNomeAccessibile(QObject *controllo, const QString &atteso)
    {
        auto *interfaccia = QAccessible::queryAccessibleInterface(controllo);
        QVERIFY(interfaccia);
        QCOMPARE(interfaccia->text(QAccessible::Name), atteso);
    }

private slots:
    void initTestCase()
    {
        QVERIFY(directory_.isValid());
        const auto programma = directory_.filePath("comando-finto");
        argomenti_ = directory_.filePath("argomenti");
        QVERIFY(scriviFile(programma, R"(#!/bin/sh
printf '%s\n' "$@" '--fine--' >> "$TUMAS_ARGOMENTI"
if [ -n "$TUMAS_STDOUT" ]; then cat "$TUMAS_STDOUT"; fi
)"));
        QVERIFY(QFile::setPermissions(programma, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma));
        qputenv("TUMAS_ARGOMENTI", QFile::encodeName(argomenti_));
        qunsetenv("TUMAS_STDOUT");
    }

    void elencoValido_data()
    {
        QTest::addColumn<QString>("testo");
        QTest::addColumn<QVariantList>("attese");
        const QVariantList dueApplicazioni{datiCalcolatrice, datiEditor};
        QTest::newRow("due-applicazioni") << intestazione + calcolatrice + editor << dueApplicazioni;
        QTest::newRow("righe-vuote") << "\n   \n" + intestazione + calcolatrice + "\n   \n" + editor
            << dueApplicazioni;
        QTest::newRow("solo-intestazione") << intestazione << QVariantList{};
        QTest::newRow("crlf") << QString(intestazione + calcolatrice + editor).replace("\n", "\r\n")
            << dueApplicazioni;
    }

    void elencoValido()
    {
        QFETCH(QString, testo);
        QFETCH(QVariantList, attese);
        ElencoApplicazioni applicazioni;
        QVERIFY(applicazioni.leggi(testo));
        QCOMPARE(applicazioni.applicazioni(), attese);
        QVERIFY(applicazioni.errore().isEmpty());
    }

    void elencoNonValido_data()
    {
        QTest::addColumn<QString>("testo");
        QTest::addColumn<QString>("errore");
        QTest::newRow("senza-intestazione") << calcolatrice + intestazione
            << QStringLiteral("output di tumas list non valido: manca l'intestazione.");
        QTest::newRow("tre-campi") << intestazione + editor + "\n   \norg.gnome.Software\tSoftware\t49.0"
            << QStringLiteral("output di tumas list non valido alla riga 5: attesi 4 campi, trovati 3.");
        QTest::newRow("cinque-campi") << intestazione + "org.gnome.Software\tSoftware\t49.0\tflathub\textra"
            << QStringLiteral("output di tumas list non valido alla riga 2: attesi 4 campi, trovati 5.");
    }

    void elencoNonValido()
    {
        QFETCH(QString, testo);
        QFETCH(QString, errore);
        ElencoApplicazioni applicazioni;
        QVERIFY(applicazioni.leggi(intestazione + calcolatrice));
        QVERIFY(!applicazioni.leggi(testo));
        QCOMPARE(applicazioni.errore(), errore);
        QCOMPARE(applicazioni.applicazioni(), QVariantList{datiCalcolatrice});
        QVERIFY(applicazioni.leggi(intestazione));
        QVERIFY(applicazioni.errore().isEmpty());
        QVERIFY(applicazioni.applicazioni().isEmpty());
    }

    void argomentiSeparati_data()
    {
        QTest::addColumn<QStringList>("argomenti");
        QTest::addColumn<QByteArray>("attesi");
        QTest::newRow("install") << QStringList{"install", "org.gnome.Calculator", "--yes"}
            << QByteArray("install\norg.gnome.Calculator\n--yes\n--fine--\n");
        QTest::newRow("remove") << QStringList{"remove", "org.gnome.Calculator", "--yes"}
            << QByteArray("remove\norg.gnome.Calculator\n--yes\n--fine--\n");
        QTest::newRow("search") << QStringList{"search", "editor di testo"}
            << QByteArray("search\neditor di testo\n--fine--\n");
        QTest::newRow("list") << QStringList{"list"} << QByteArray("list\n--fine--\n");
        QTest::newRow("id-con-separatori") << QStringList{"install", "a b;c", "--yes"}
            << QByteArray("install\na b;c\n--yes\n--fine--\n");
    }

    void argomentiSeparati()
    {
        QFETCH(QStringList, argomenti);
        QFETCH(QByteArray, attesi);
        QVERIFY(scriviFile(argomenti_, {}));
        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        comando.esegui(argomenti, argomenti.first() == "list" ? comando.timeoutBreve() : comando.timeoutLungo());
        QTRY_COMPARE_WITH_TIMEOUT(finito.size(), 1, 5000);
        QCOMPARE(finito.first().at(0).toInt(), 0);
        QFile file(argomenti_);
        QVERIFY(file.open(QIODevice::ReadOnly));
        QCOMPARE(file.readAll(), attesi);
    }

    void nomiAccessibili()
    {
        const auto elenco = directory_.filePath("elenco-applicazioni");
        QVERIFY(scriviFile(elenco, (intestazione + calcolatrice
            + QStringLiteral("org.gnome.TextEditor\t   \t49.0\tflathub\n")).toUtf8()));
        QVERIFY(scriviFile(argomenti_, {}));
        QVERIFY(qputenv("TUMAS_STDOUT", QFile::encodeName(elenco)));
        const auto pulisci = qScopeGuard([] { qunsetenv("TUMAS_STDOUT"); });

        ComandoTumas comando;
        QSignalSpy finito(&comando, &ComandoTumas::finito);
        qmlRegisterType<ElencoApplicazioni>("Tumas.Center", 1, 0, "ElencoApplicazioni");
        QQmlApplicationEngine motore;
        motore.setInitialProperties({{"comando", QVariant::fromValue(&comando)}, {"letturaRichiesta", true}});
        motore.load(QUrl(QStringLiteral("qrc:/PaginaApplicazioni.qml")));
        QCOMPARE(motore.rootObjects().size(), 1);
        auto *pagina = qobject_cast<QQuickItem *>(motore.rootObjects().constFirst());
        QVERIFY(pagina);
        QTRY_COMPARE_WITH_TIMEOUT(finito.size(), 1, 5000);
        QCOMPARE(finito.first().at(0).toInt(), 0);
        QVERIFY(pagina->property("elencoLetto").toBool());

        const struct {
            const char *oggetto;
            QString nome;
            QString testo;
        } campi[] = {
            {"campoRicerca", QStringLiteral("Cerca su Flathub"), QStringLiteral("calcolatrice")},
            {"campoId", QStringLiteral("ID dell'applicazione"), QStringLiteral("org.gnome.Calculator")},
        };
        for (const auto &campo : campi) {
            auto *controllo = cercaControllo(pagina, QString::fromLatin1(campo.oggetto));
            QVERIFY2(controllo, campo.oggetto);
            QCOMPARE(controllo->property("placeholderText").toString(), campo.nome);
            verificaNomeAccessibile(controllo, campo.nome);
            QVERIFY(controllo->setProperty("text", campo.testo));
            QCOMPARE(controllo->property("text").toString(), campo.testo);
            verificaNomeAccessibile(controllo, campo.nome);
        }

        auto *risultato = cercaControllo(pagina, QStringLiteral("risultato"));
        QVERIFY(risultato);
        verificaNomeAccessibile(risultato, QStringLiteral("Risultati della ricerca"));

        const struct {
            const char *oggetto;
            QString testo;
            QString nome;
        } pulsanti[] = {
            {"installaDaId", QStringLiteral("Installa"), QStringLiteral("Installa l'applicazione con l'ID indicato")},
            {"rimuoviDaId", QStringLiteral("Rimuovi"), QStringLiteral("Rimuovi l'applicazione con l'ID indicato")},
            {"rimuovi-org.gnome.Calculator", QStringLiteral("Rimuovi"), QStringLiteral("Rimuovi Calcolatrice")},
            {"rimuovi-org.gnome.TextEditor", QStringLiteral("Rimuovi"), QStringLiteral("Rimuovi org.gnome.TextEditor")},
        };
        for (const auto &pulsante : pulsanti) {
            auto *controllo = cercaControllo(pagina, QString::fromLatin1(pulsante.oggetto));
            QVERIFY2(controllo, pulsante.oggetto);
            QCOMPARE(controllo->property("text").toString(), pulsante.testo);
            verificaNomeAccessibile(controllo, pulsante.nome);
        }
    }
};

QTEST_MAIN(TestApplicazioni)
#include "tst_applicazioni.moc"
