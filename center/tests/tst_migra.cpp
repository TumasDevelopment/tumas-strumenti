#include "comandotumas.h"

#include <QAccessible>
#include <QFile>
#include <QFontMetricsF>
#include <QQmlApplicationEngine>
#include <QQmlListReference>
#include <QQuickItem>
#include <QQuickWindow>
#include <QRegularExpression>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QtTest>

namespace {
const QByteArray radice = "/run/media/Disco di prova/Users/Utente d'esempio";
const QByteArray profilo = R"({
    "nome": "Utente d'esempio", "radice": "/run/media/Disco di prova/Users/Utente d'esempio",
    "cartelle": [
        {"nome":"Downloads","percorso":"/sorgente/Downloads","file":1,"byte":1024},
        {"nome":"Desktop","percorso":"/sorgente/Desktop","file":3,"byte":3072},
        {"nome":"Documents","percorso":"/sorgente/Documents","file":12,"byte":1048576},
        {"nome":"Pictures","percorso":"/sorgente/Pictures","file":2,"byte":2048},
        {"nome":"Music","percorso":"/sorgente/Music","file":1,"byte":12},
        {"nome":"Videos","percorso":"/sorgente/Videos","file":1,"byte":1073741824},
        {"nome":"OneDrive/Documents","percorso":"/sorgente/OneDrive/Documents","file":2,"byte":1024},
        {"nome":"OneDrive/Documenti","percorso":"/sorgente/OneDrive/Documenti","file":5,"byte":2048}
    ]
})";
const QByteArray altroProfilo = R"({"nome":"Altro","radice":"/sorgente/Users/Altro","cartelle":[
    {"nome":"OneDrive/Immagini","percorso":"/sorgente/OneDrive/Immagini","file":1,"byte":1024}
]})";
const QByteArray simulazione = R"({"copiati":10,"gia_presenti":2,"saltati":1,"errori":0,
    "byte":34567,"prova":true,"onedrive_non_copiate":[]})";
const QByteArray cerca = "migrate\nfind\n--json\n--fine--\n";
const QByteArray tutte = "desktop,documents,pictures,music,videos,downloads";

QByteArray ricerca(const QByteArray &profili)
{
    return "{\"profili\":[" + profili + "],\"ntfs_non_montate\":[],\"bitlocker\":[],\"errori\":[]}";
}

QByteArray argomentiCopia(const QByteArray &cartelle, bool oneDrive, bool prova)
{
    return "migrate\ncopy\n--from\n" + radice + '\n' + (oneDrive ? "--onedrive\n" : "")
        + "--folders\n" + cartelle + '\n' + (prova ? "--dry-run\n" : "") + "--json\n--fine--\n";
}

QQuickItem *controllo(QQuickItem *radice, const QString &nome)
{
    if (radice->objectName() == nome)
        return radice;
    for (auto *figlio : radice->childItems()) {
        if (auto *trovato = controllo(figlio, nome))
            return trovato;
    }
    return nullptr;
}

QString testo(QQuickItem *radice, const QString &nome)
{
    const auto *voce = controllo(radice, nome);
    return voce && voce->isVisible() ? voce->property("text").toString() : QString();
}

bool premi(QQuickItem *pagina, const QString &nome)
{
    auto *voce = controllo(pagina, nome);
    return voce && voce->isVisible() && voce->isEnabled() && QMetaObject::invokeMethod(voce, "click");
}

struct Vista {
    QQuickWindow finestra;
    ComandoTumas comando;
    QSignalSpy finito{&comando, &ComandoTumas::finito};
    QQmlApplicationEngine motore;

    QQuickItem *apri()
    {
        motore.setInitialProperties({{"comando", QVariant::fromValue(&comando)}, {"letturaRichiesta", true}});
        motore.load(QUrl("qrc:/PaginaMigra.qml"));
        auto *pagina = qobject_cast<QQuickItem *>(motore.rootObjects().value(0));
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

class TestMigra : public QObject
{
    Q_OBJECT

    QTemporaryDir directory_;

    bool scrivi(const QString &nome, const QByteArray &contenuto = {})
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
        QVERIFY(scrivi("comando-finto", R"script(#!/bin/bash
printf '%s\n' "$@" '--fine--' >> "$TUMAS_MIGRA_PROVA/argomenti"
[ "$1" = migrate ] || exit 99
case "$2" in
    find) risposta=find ;;
    copy)
        risposta=copy
        for arg in "$@"; do
            [ "$arg" != --dry-run ] || risposta=simula
        done
        ;;
    *) exit 99 ;;
esac
while [ -f "$TUMAS_MIGRA_PROVA/attendi-$risposta" ]; do
    [ "$SECONDS" -lt 10 ] || exit 124
    read -r -t 0.02 || :
done
cat "$TUMAS_MIGRA_PROVA/$risposta"
cat "$TUMAS_MIGRA_PROVA/stderr-$risposta" >&2
exit "$(cat "$TUMAS_MIGRA_PROVA/codice-$risposta")"
)script"));
        const auto programma = directory_.filePath("comando-finto");
        QVERIFY(QFile::setPermissions(programma, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma));
        qputenv("TUMAS_MIGRA_PROVA", QFile::encodeName(directory_.path()));
    }

    void init()
    {
        QVERIFY(scrivi("argomenti"));
        QVERIFY(scrivi("find", ricerca(profilo)));
        QVERIFY(scrivi("simula", simulazione));
        QVERIFY(scrivi("copy", QByteArray(simulazione).replace("true", "false")));
        for (const QString &risposta : {QString("find"), QString("simula"), QString("copy")}) {
            const auto attesa = directory_.filePath("attendi-" + risposta);
            QVERIFY(!QFile::exists(attesa) || QFile::remove(attesa));
            QVERIFY(scrivi("codice-" + risposta, "0"));
            QVERIFY(scrivi("stderr-" + risposta));
        }
    }

    void trovaProfili()
    {
        QVERIFY(scrivi("attendi-find"));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(testo(pagina, "ricercaInCorso"), QString("Ricerca dei profili in corso…"));
        QTRY_COMPARE(argomenti(), cerca);
        QVERIFY(!controllo(pagina, "cercaProfili")->isEnabled());
        QVERIFY(QFile::remove(directory_.filePath("attendi-find")));
        QTRY_COMPARE(vista.finito.size(), 1);
        auto *scelta = controllo(pagina, "sceltaProfilo");
        QVERIFY(scelta && scelta->isVisible());
        QCOMPARE(scelta->property("currentIndex").toInt(), 0);
        QCOMPARE(scelta->property("currentText").toString(), "Utente d'esempio (" + QString::fromUtf8(radice) + ")");
        auto *contenuto = scelta->property("contentItem").value<QQuickItem *>();
        QVERIFY(contenuto && !contenuto->inherits("QQuickText"));
        for (const auto *nome : {"nessunProfilo", "ntfsNonMontate", "bitlocker", "erroriLettura"})
            QVERIFY(!controllo(pagina, nome)->isVisible());

        QVERIFY(scrivi("find", R"({
            "profili":[],
            "ntfs_non_montate":[{"percorso":"/dev/esempio1","etichetta":"Dati"},
                                {"percorso":"/dev/esempio2","etichetta":null}],
            "bitlocker":[{"percorso":"/dev/esempio3"}],
            "errori":[{"percorso":"/sorgente/riservata","messaggio":"Permesso negato"}]
        })"));
        QVERIFY(premi(pagina, "cercaProfili"));
        QTRY_COMPARE(vista.finito.size(), 2);
        QCOMPARE(argomenti(), cerca.repeated(2));
        QCOMPARE(testo(pagina, "nessunProfilo"),
                 QString("Nessun profilo di Windows trovato sui dischi montati."));
        QVERIFY(!scelta->isVisible());
        QCOMPARE(scelta->property("currentIndex").toInt(), -1);
        for (const auto *nome : {"ntfsNonMontate", "bitlocker", "erroriLettura"})
            QVERIFY(controllo(pagina, nome)->isVisible());
    }

    void accorciaProfiloLungo()
    {
        QTest::failOnWarning(QRegularExpression(".*Binding loop.*"));
        const QByteArray nome = "Profilo lungo " + QByteArray(300, 'X');
        const QByteArray profiloLungo = QByteArray(profilo).replace("\"nome\": \"Utente d'esempio\"",
                                                                   "\"nome\": \"" + nome + "\"");
        QVERIFY(scrivi("find", ricerca(profiloLungo + "," + altroProfilo)));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 1);
        auto *scelta = controllo(pagina, "sceltaProfilo");
        QVERIFY(scelta && scelta->isVisible());
        const auto displayText = [scelta] { return scelta->property("displayText").toString(); };
        QCOMPARE(scelta->property("currentIndex").toInt(), -1);
        QCOMPARE(displayText(), QString("Scegli un profilo"));
        auto *interfaccia = QAccessible::queryAccessibleInterface(scelta);
        QVERIFY(interfaccia);
        QCOMPARE(interfaccia->text(QAccessible::Name), QStringLiteral("Scegli un profilo"));

        QVERIFY(scelta->setProperty("currentIndex", 0));
        const QString testoIntero = QString::fromUtf8(nome + " (" + radice + ")");
        QCOMPARE(scelta->property("currentText").toString(), testoIntero);
        QTRY_VERIFY(displayText() != testoIntero);
        QCOMPARE(interfaccia->text(QAccessible::Name), QStringLiteral("Profilo: %1").arg(testoIntero));
        const QString testoAccorciato = displayText();
        QVERIFY(testoAccorciato.startsWith("Profilo lungo "));
        QVERIFY(testoAccorciato.endsWith("Utente d'esempio)"));
        const QFontMetricsF metriche(scelta->property("font").value<QFont>());
        QVERIFY(metriche.horizontalAdvance(testoAccorciato) <= scelta->width());

        pagina->setWidth(400);
        vista.finestra.resize(400, 600);
        QTRY_VERIFY(displayText().size() < testoAccorciato.size());
        QVERIFY(metriche.horizontalAdvance(displayText()) <= scelta->width());

        QVERIFY(scelta->setProperty("currentIndex", 1));
        QTRY_COMPARE(displayText(), scelta->property("currentText").toString());
        QCOMPARE(interfaccia->text(QAccessible::Name), QStringLiteral("Profilo: Altro (/sorgente/Users/Altro)"));
    }

    void argomentiSimulazione_data()
    {
        QTest::addColumn<bool>("unaCartella");
        QTest::addColumn<bool>("oneDrive");
        QTest::newRow("tutte") << false << false;
        QTest::newRow("tutte-onedrive") << false << true;
        QTest::newRow("una") << true << false;
        QTest::newRow("una-onedrive") << true << true;
    }

    void argomentiSimulazione()
    {
        QFETCH(bool, unaCartella);
        QFETCH(bool, oneDrive);
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 1);
        QVERIFY(!controllo(pagina, "copia")->isEnabled());
        const auto *onedrive = controllo(pagina, "copiaOneDrive");
        QVERIFY(onedrive && onedrive->isVisible() && !onedrive->property("checked").toBool());
        QVERIFY(testo(pagina, "cartella-documents").contains("12 file"));
        QVERIFY(testo(pagina, "cartella-music").contains("12 byte"));
        QVERIFY(testo(pagina, "cartella-desktop").contains("KiB"));
        QVERIFY(testo(pagina, "cartella-videos").contains("GiB"));
        for (const auto &nome : tutte.split(',')) {
            const auto oggetto = QString("cartella-") + QString::fromLatin1(nome);
            auto *casella = controllo(pagina, oggetto);
            QVERIFY(casella && casella->isVisible() && casella->property("checked").toBool());
            if (unaCartella)
                QVERIFY(premi(pagina, oggetto));
        }
        if (unaCartella) {
            QVERIFY(!controllo(pagina, "simula")->isEnabled());
            QVERIFY(premi(pagina, "cartella-documents"));
        }
        if (oneDrive) {
            QVERIFY(premi(pagina, "copiaOneDrive"));
            QVERIFY(testo(pagina, "cartella-documents").contains("19 file"));
        }
        QVERIFY(premi(pagina, "simula"));
        QTRY_COMPARE(vista.finito.size(), 2);
        QCOMPARE(argomenti(), cerca + argomentiCopia(unaCartella ? QByteArray("documents") : tutte, oneDrive, true));
        QVERIFY(testo(pagina, "riepilogoMigra").startsWith("Da copiare: 10 file"));
        QVERIFY(controllo(pagina, "copia")->isEnabled());
    }

    void invalidaSimulazione()
    {
        QVERIFY(scrivi("find", ricerca(profilo + "," + altroProfilo)));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 1);
        auto *scelta = controllo(pagina, "sceltaProfilo");
        auto *copia = controllo(pagina, "copia");
        QCOMPARE(scelta->property("currentIndex").toInt(), -1);
        QVERIFY(scelta->setProperty("currentIndex", 0));
        for (const auto *nome : {"cartella-music", "copiaOneDrive"}) {
            QVERIFY(premi(pagina, "simula"));
            QTRY_VERIFY(copia->isEnabled());
            auto *casella = controllo(pagina, nome);
            QVERIFY(casella->setProperty("checked", !casella->property("checked").toBool()));
            QVERIFY(!copia->isEnabled());
            QVERIFY(premi(pagina, nome));
            QVERIFY(!copia->isEnabled());
        }
        QVERIFY(premi(pagina, "simula"));
        QTRY_VERIFY(copia->isEnabled());
        QVERIFY(scelta->setProperty("currentIndex", 1));
        QVERIFY(!copia->isEnabled());
        QVERIFY(!controllo(pagina, "cartella-music"));
        QVERIFY(controllo(pagina, "cartella-pictures")->isVisible());
        QVERIFY(scelta->setProperty("currentIndex", 0));
        QVERIFY(!copia->isEnabled());

        QVERIFY(premi(pagina, "simula"));
        QTRY_VERIFY(copia->isEnabled());
        QVERIFY(premi(pagina, "cercaProfili"));
        QVERIFY(!copia->isEnabled());
        QTRY_COMPARE(vista.finito.size(), 6);
        QCOMPARE(scelta->property("currentIndex").toInt(), 0);
        QVERIFY(!copia->isEnabled());

        QVERIFY(scrivi("find", ricerca(altroProfilo)));
        QVERIFY(premi(pagina, "cercaProfili"));
        QTRY_COMPARE(vista.finito.size(), 7);
        QCOMPARE(scelta->property("currentIndex").toInt(), -1);
        QVERIFY(!copia->isEnabled());
    }

    void confermaECopia_data()
    {
        QTest::addColumn<bool>("parziale");
        QTest::newRow("riuscita") << false;
        QTest::newRow("parziale") << true;
    }

    void confermaECopia()
    {
        QFETCH(bool, parziale);
        QVERIFY(scrivi("attendi-copy"));
        if (parziale) {
            QVERIFY(scrivi("codice-copy", "1"));
            QVERIFY(scrivi("stderr-copy", "File non copiato: esempio\n"));
            QVERIFY(scrivi("copy", QByteArray(simulazione).replace("true", "false").replace("\"errori\":0", "\"errori\":1")));
        }
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 1);
        QVERIFY(premi(pagina, "simula"));
        QTRY_COMPARE(vista.finito.size(), 2);
        auto *dialogo = pagina->findChild<QObject *>("confermaCopia");
        QVERIFY(dialogo);
        QQmlListReference azioni(dialogo, "customFooterActions");
        QCOMPARE(azioni.count(), 2);
        QCOMPARE(azioni.at(0)->property("text").toString(), QString("Copia"));
        QCOMPARE(azioni.at(1)->property("text").toString(), QString("Annulla"));
        const auto primaDellaCopia = cerca + argomentiCopia(tutte, false, true);
        QVERIFY(premi(pagina, "copia"));
        QTRY_VERIFY(dialogo->property("opened").toBool());
        QVERIFY(dialogo->property("subtitle").toString().contains("10 file"));
        QCOMPARE(argomenti(), primaDellaCopia);
        QVERIFY(QMetaObject::invokeMethod(azioni.at(1), "trigger"));
        QTRY_VERIFY(!dialogo->property("visible").toBool());
        QCOMPARE(argomenti(), primaDellaCopia);

        QVERIFY(premi(pagina, "copia"));
        QTRY_VERIFY(dialogo->property("opened").toBool());
        QVERIFY(QMetaObject::invokeMethod(azioni.at(0), "trigger"));
        QTRY_COMPARE(argomenti(), primaDellaCopia + argomentiCopia(tutte, false, false));
        QTRY_VERIFY(controllo(pagina, "operazioneInCorso")->isVisible());
        QVERIFY(vista.comando.operazioneInCorso());
        for (const auto *nome : {"cercaProfili", "sceltaProfilo", "cartella-desktop", "copiaOneDrive", "simula", "copia"})
            QVERIFY(!controllo(pagina, nome)->isEnabled());
        QVERIFY(QFile::remove(directory_.filePath("attendi-copy")));
        QTRY_COMPARE(vista.finito.size(), 3);
        QVERIFY(!controllo(pagina, "operazioneInCorso")->isVisible());
        QVERIFY(testo(pagina, "riepilogoMigra").startsWith("Copiati: 10 file"));
        QCOMPARE(controllo(pagina, "avvisoMigra")->isVisible(), parziale);
        QCOMPARE(testo(pagina, "erroreMigra"), parziale ? QString("File non copiato: esempio") : QString());
        QVERIFY(!controllo(pagina, "copia")->isEnabled());
    }

    void esitiSimulazione_data()
    {
        QTest::addColumn<QByteArray>("codice");
        QTest::addColumn<QByteArray>("risposta");
        QTest::addColumn<QByteArray>("dettagli");
        QTest::addColumn<QString>("errore");
        QTest::addColumn<bool>("parziale");
        QTest::newRow("parziale") << QByteArray("1") << QByteArray(simulazione).replace("\"errori\":0", "\"errori\":1")
            << QByteArray("File non leggibile: <esempio>\n") << QString("File non leggibile: <esempio>") << true;
        QTest::newRow("fatale") << QByteArray("1") << QByteArray()
            << QByteArray("Spazio insufficiente.\n") << QString("Spazio insufficiente.") << false;
        QTest::newRow("senza-dettagli") << QByteArray("1") << QByteArray("{}")
            << QByteArray() << QString("Operazione non riuscita (codice 1).") << false;
        QTest::newRow("json-non-valido") << QByteArray("0") << QByteArray("{")
            << QByteArray() << QString("Risposta di tumas non valida.") << false;
        QTest::newRow("riepilogo-incompleto") << QByteArray("0") << QByteArray("{\"prova\":true,\"copiati\":10}")
            << QByteArray() << QString("Risposta di tumas non valida.") << false;
    }

    void esitiSimulazione()
    {
        QFETCH(QByteArray, codice);
        QFETCH(QByteArray, risposta);
        QFETCH(QByteArray, dettagli);
        QFETCH(QString, errore);
        QFETCH(bool, parziale);
        QVERIFY(scrivi("codice-simula", codice));
        QVERIFY(scrivi("simula", risposta));
        QVERIFY(scrivi("stderr-simula", dettagli));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 1);
        QVERIFY(premi(pagina, "simula"));
        QTRY_COMPARE(vista.finito.size(), 2);
        QCOMPARE(testo(pagina, "erroreMigra"), errore);
        QCOMPARE(controllo(pagina, "avvisoMigra")->isVisible(), parziale);
        QCOMPARE(controllo(pagina, "riepilogoMigra")->isVisible(), parziale);
        QCOMPARE(controllo(pagina, "copia")->isEnabled(), parziale);
        if (parziale)
            QVERIFY(testo(pagina, "riepilogoMigra").contains("Errori: 1"));
    }
};

QTEST_MAIN(TestMigra)
#include "tst_migra.moc"
