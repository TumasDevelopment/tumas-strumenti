#include "comandotumas.h"

#include <QFile>
#include <QQmlApplicationEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QtTest>

namespace {
const QByteArray statoValido =
    "{\"wine\":\"wine-10.0\",\"bottles\":false,\"steam\":true,\"heroic\":false,"
    "\"dxvk\":true,\"ntsync\":true,\"gamemode\":false}";
const QByteArray elencoValido =
    "[{\"nome\":\"Esempio Uno\",\"stato\":\"parziale\",\"via\":\"bottles\",\"nota\":\"Nota\","
    "\"protondb\":\"https://www.protondb.com/search?q=Esempio%20Uno\"},"
    "{\"nome\":\"Altro\",\"stato\":\"non funziona\",\"via\":\"nessuna\",\"nota\":null,\"protondb\":\"\"}]";
const QByteArray argomentiAttesi = "compat\nstatus\n--json\n--fine--\ncompat\nlist\n--json\n--fine--\n";

bool scriviFile(const QString &percorso, const QByteArray &contenuto)
{
    QFile file(percorso);
    return file.open(QIODevice::WriteOnly | QIODevice::Truncate)
        && file.write(contenuto) == contenuto.size();
}

QQuickItem *cercaControllo(QQuickItem *radice, const QString &nome)
{
    if (radice->objectName() == nome)
        return radice;
    for (auto *figlio : radice->childItems()) {
        if (auto *controllo = cercaControllo(figlio, nome))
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
    QQuickWindow finestra;
    ComandoTumas comando;
    QSignalSpy finito{&comando, &ComandoTumas::finito};
    QQmlApplicationEngine motore;

    QQuickItem *apri()
    {
        motore.setInitialProperties({{"comando", QVariant::fromValue(&comando)}, {"letturaRichiesta", true}});
        motore.load(QUrl(QStringLiteral("qrc:/PaginaCompat.qml")));
        if (motore.rootObjects().size() != 1)
            return nullptr;
        auto *pagina = qobject_cast<QQuickItem *>(motore.rootObjects().constFirst());
        if (pagina) {
            pagina->setParentItem(finestra.contentItem());
            pagina->setSize(QSizeF(800, 600));
            finestra.resize(800, 600);
            finestra.show();
        }
        return pagina;
    }
};
}

class TestCompat : public QObject
{
    Q_OBJECT

    QTemporaryDir directory_;

    QByteArray argomenti() const
    {
        QFile file(directory_.filePath("argomenti"));
        return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
    }

private slots:
    void initTestCase()
    {
        QVERIFY(directory_.isValid());
        const auto programma = directory_.filePath("comando-finto");
        QVERIFY(scriviFile(programma,
            "#!/bin/sh\n"
            "printf '%s\\n' \"$@\" '--fine--' >> \"$TUMAS_COMPAT_PROVA/argomenti\"\n"
            "[ \"$#\" -eq 3 ] && [ \"$1\" = compat ] && [ \"$3\" = --json ] || exit 99\n"
            "case \"$2\" in\n"
            "    status)\n"
            "        cat \"$TUMAS_COMPAT_PROVA/status\"\n"
            "        if [ -s \"$TUMAS_COMPAT_PROVA/stderr\" ]; then\n"
            "            cat \"$TUMAS_COMPAT_PROVA/stderr\" >&2\n"
            "            exit 1\n"
            "        fi\n"
            "        ;;\n"
            "    list) cat \"$TUMAS_COMPAT_PROVA/list\" ;;\n"
            "    *) exit 99 ;;\n"
            "esac\n"));
        QVERIFY(QFile::setPermissions(programma, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma));
        qputenv("TUMAS_COMPAT_PROVA", QFile::encodeName(directory_.path()));
    }

    void init()
    {
        QVERIFY(scriviFile(directory_.filePath("argomenti"), {}));
        QVERIFY(scriviFile(directory_.filePath("stderr"), {}));
        QVERIFY(scriviFile(directory_.filePath("status"), statoValido));
        QVERIFY(scriviFile(directory_.filePath("list"), elencoValido));
    }

    void datiValidi_data()
    {
        QTest::addColumn<bool>("wineInstallato");
        QTest::newRow("versione") << true;
        QTest::newRow("wine-assente") << false;
    }

    void datiValidi()
    {
        QFETCH(bool, wineInstallato);
        if (!wineInstallato) {
            QByteArray stato = statoValido;
            QVERIFY(scriviFile(directory_.filePath("status"), stato.replace("\"wine-10.0\"", "null")));
        }
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 2);
        QCOMPARE(argomenti(), argomentiAttesi);
        QCOMPARE(testo(pagina, "statoWine"),
                 wineInstallato ? QString("Wine: wine-10.0") : QString("Wine: non installato"));
        QCOMPARE(testo(pagina, "statoBottles"), QString("Bottles: non installato"));
        QCOMPARE(testo(pagina, "statoSteam"), QString("Steam: installato"));
        QCOMPARE(testo(pagina, "statoHeroic"), QString("Heroic: non installato"));
        QCOMPARE(testo(pagina, "statoDxvk"), QString("DXVK: installato"));
        QCOMPARE(testo(pagina, "statoNtsync"), QString("NTSYNC: attivo"));
        QCOMPARE(testo(pagina, "statoGamemode"), QString("GameMode: non attivo"));
        QCOMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
    }

    void ricerca()
    {
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
        QCOMPARE(testo(pagina, "programma-Altro"), QString("Altro"));
        auto *campo = cercaControllo(pagina, "cercaProgramma");
        QVERIFY(campo && campo->isVisible());
        QVERIFY(campo->setProperty("text", "SeMP"));
        QTRY_VERIFY(testo(pagina, "programma-Altro").isEmpty());
        QCOMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
        QVERIFY(campo->setProperty("text", "assente"));
        QTRY_COMPARE(testo(pagina, "nessunProgramma"), QString("Nessun programma trovato."));
        QVERIFY(testo(pagina, "programma-Esempio Uno").isEmpty());
        QVERIFY(testo(pagina, "programma-Altro").isEmpty());
        QCOMPARE(argomenti(), argomentiAttesi);

        QVERIFY(scriviFile(directory_.filePath("list"), "[]"));
        auto *aggiorna = cercaControllo(pagina, "aggiornaCompat");
        QVERIFY(aggiorna && aggiorna->isEnabled());
        QVERIFY(QMetaObject::invokeMethod(aggiorna, "clicked"));
        QTRY_COMPARE(testo(pagina, "nessunProgramma"), QString("Nessun programma nell'elenco."));
        QCOMPARE(argomenti(), argomentiAttesi.repeated(2));
    }

    void statoFallito()
    {
        QVERIFY(scriviFile(directory_.filePath("stderr"), "Lettura dello stato fallita.\n"));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 2);
        QCOMPARE(vista.finito.first().at(0).toInt(), 1);
        QCOMPARE(testo(pagina, "erroreStato"), QString("Lettura dello stato fallita."));
        QCOMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
        QCOMPARE(argomenti(), argomentiAttesi);
        QVERIFY(pagina->property("operazione").toString().isEmpty());
    }

    void jsonNonValido_data()
    {
        QTest::addColumn<QString>("lettura");
        QTest::addColumn<QByteArray>("risposta");
        QTest::newRow("stato-sintassi") << QString("status") << QByteArray("{");
        QTest::newRow("stato-tipo") << QString("status") << QByteArray("[]");
        QTest::newRow("elenco-sintassi") << QString("list") << QByteArray("[");
        QTest::newRow("elenco-tipo") << QString("list") << QByteArray("{}");
    }

    void jsonNonValido()
    {
        QFETCH(QString, lettura);
        QFETCH(QByteArray, risposta);
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 2);
        QCOMPARE(testo(pagina, "statoWine"), QString("Wine: wine-10.0"));
        QCOMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
        QVERIFY(scriviFile(directory_.filePath(lettura), risposta));
        auto *aggiorna = cercaControllo(pagina, "aggiornaCompat");
        QVERIFY(aggiorna && aggiorna->isEnabled());
        QVERIFY(QMetaObject::invokeMethod(aggiorna, "clicked"));
        QTRY_COMPARE(vista.finito.size(), 4);
        const QString errore = lettura == "status" ? "erroreStato" : "erroreElenco";
        QCOMPARE(testo(pagina, errore), QString("Risposta di tumas non valida."));
        QCOMPARE(testo(pagina, "statoWine"), QString("Wine: wine-10.0"));
        QCOMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
        QCOMPARE(argomenti(), argomentiAttesi.repeated(2));
        QVERIFY(pagina->property("operazione").toString().isEmpty());
    }
};

QTEST_MAIN(TestCompat)
#include "tst_compat.moc"
