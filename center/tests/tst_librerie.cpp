#include "comandotumas.h"
#include <QAccessible>
#include <QFile>
#include <QQmlApplicationEngine>
#include <QQmlListReference>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QtTest>

namespace {
const QByteArray letture = "codec\nstatus\n--json\n--fine--\nlibs\nlist\n--json\n--fine--\n";
const QByteArray attribuzione = "OpenH264 Video Codec provided by Cisco Systems, Inc.";
const QByteArray gruppi = R"([
    {"nome":"qt5","descrizione":"<b>Programmi Qt 5</b>","dimensione_mb":180,"stato":"non-installato","pacchetti":["qt5-qtbase","qt5-qtdeclarative"]},
    {"nome":"gtk","descrizione":"Programmi GTK","dimensione_mb":null,"stato":"installato","pacchetti":["gtk2"]},
    {"nome":"media","descrizione":"Multimedia","dimensione_mb":10,"stato":"pronto","pacchetti":["media"]},
    {"nome":"java","descrizione":"Java","dimensione_mb":20,"stato":"tolto","pacchetti":["java"]},
    {"nome":"extra","descrizione":"Extra","dimensione_mb":30,"stato":"parziale","pacchetti":["extra"]},
    {"nome":"altro","descrizione":"Altro","dimensione_mb":0,"stato":"nuovo","pacchetti":[]}
])";

QByteArray codec(const QByteArray &stato)
{
    return "{\"stato\":\"" + stato + "\",\"versione\":"
        + (stato == "da-scaricare" ? "null" : "\"2.6.0\"")
        + ",\"attribuzione\":\"" + attribuzione + "\"}";
}

QQuickItem *cerca(QQuickItem *radice, const QString &nome)
{
    if (radice->objectName() == nome)
        return radice;
    for (auto *figlio : radice->childItems()) {
        if (auto *controllo = cerca(figlio, nome))
            return controllo;
    }
    return nullptr;
}

struct Vista {
    QQuickWindow finestra;
    ComandoTumas comando;
    QSignalSpy finito{&comando, &ComandoTumas::finito};
    QQmlApplicationEngine motore;
    QQuickItem *pagina = nullptr;
    void apri()
    {
        motore.setInitialProperties({{"comando", QVariant::fromValue(&comando)}, {"letturaRichiesta", true}});
        motore.load(QUrl("qrc:/PaginaLibrerie.qml"));
        pagina = qobject_cast<QQuickItem *>(motore.rootObjects().value(0));
        if (pagina) {
            finestra.resize(800, 600);
            pagina->setParentItem(finestra.contentItem());
            pagina->setSize(finestra.size());
            finestra.show();
        }
    }

    QString testo(const QString &nome) const
    {
        auto *controllo = cerca(pagina, nome);
        return controllo && controllo->isVisible() ? controllo->property("text").toString() : QString();
    }
    bool premi(const QString &nome) const
    {
        auto *pulsante = cerca(pagina, nome);
        return pulsante && pulsante->isVisible() && pulsante->isEnabled()
            && QMetaObject::invokeMethod(pulsante, "clicked");
    }
};
}

class TestLibrerie : public QObject
{
    Q_OBJECT
    QTemporaryDir directory_;
    bool salva(const QString &nome, const QByteArray &contenuto = {})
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
        QVERIFY(salva("comando-finto", R"(#!/bin/bash
cd "$TUMAS_LIBRERIE_PROVA" || exit 99
printf '%s\n' "$@" '--fine--' >> argomenti
case "$*" in
    'codec status --json') risposta=codec ;;
    'libs list --json') risposta=librerie ;;
    'libs install qt5'|'libs remove gtk'|'codec enable'|'codec disable')
        risposta=modifica
        SECONDS=0
        while [ ! -f sblocco ]; do
            [ "$SECONDS" -lt 10 ] || exit 124
            read -r -t 0.02 || :
        done
        ;;
    *) exit 99 ;;
esac
if [ -f "$risposta.errore" ]; then
    cat "$risposta.errore" >&2
    exit 7
fi
cat "$risposta"
)"));
        const auto programma = directory_.filePath("comando-finto");
        QVERIFY(QFile::setPermissions(programma, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma));
        qputenv("TUMAS_LIBRERIE_PROVA", QFile::encodeName(directory_.path()));
    }

    void init()
    {
        for (const auto *nome : {"sblocco", "modifica.errore", "codec.errore", "librerie.errore"}) {
            const auto percorso = directory_.filePath(QString::fromLatin1(nome));
            QVERIFY(!QFile::exists(percorso) || QFile::remove(percorso));
        }
        QVERIFY(salva("argomenti"));
        QVERIFY(salva("codec", codec("attivo")));
        QVERIFY(salva("librerie", gruppi));
        QVERIFY(salva("modifica", " Operazione completata. \t\n"));
    }

    void lettura_data()
    {
        QTest::addColumn<QByteArray>("stato");
        QTest::addColumn<QString>("etichetta");
        QTest::addColumn<QString>("pulsante");
        QTest::newRow("attivo") << QByteArray("attivo") << QString("attivo") << QString("Disattiva");
        QTest::newRow("disattivato") << QByteArray("disattivato") << QString("disattivato") << QString("Attiva");
        QTest::newRow("da-scaricare") << QByteArray("da-scaricare") << QString("da scaricare") << QString("Scarica e attiva");
    }

    void lettura()
    {
        QFETCH(QByteArray, stato);
        QFETCH(QString, etichetta);
        QFETCH(QString, pulsante);
        QVERIFY(salva("codec", codec(stato)));
        Vista vista;
        vista.apri();
        QVERIFY(vista.pagina);
        QTRY_COMPARE(vista.finito.size(), 2);
        QCOMPARE(argomenti(), letture);
        QCOMPARE(vista.testo("codecStato"), etichetta);
        QCOMPARE(vista.testo("codecCambia"), pulsante);
        QCOMPARE(vista.testo("codecVersione"), stato == "da-scaricare" ? QString() : QString("2.6.0"));
        QCOMPARE(vista.testo("codecAttribuzione"), QString::fromUtf8(attribuzione));
        QCOMPARE(vista.testo("serveRiavvio"), QString("Alcune modifiche saranno attive dopo il riavvio."));
        const struct { QString nome; QString stato; bool installa; bool rimuovi; } attesi[] = {
            {"qt5", "non installato", true, false}, {"gtk", "installato", false, true},
            {"media", "pronto, serve un riavvio", false, true}, {"java", "tolto al prossimo riavvio", true, false},
            {"extra", "installato in parte", true, true}, {"altro", "nuovo", false, false}
        };
        for (const auto &gruppo : attesi) {
            QCOMPARE(vista.testo("gruppoStato-" + gruppo.nome), gruppo.stato);
            QCOMPARE(vista.testo("gruppoInstalla-" + gruppo.nome), gruppo.installa ? QString("Installa") : QString());
            QCOMPARE(vista.testo("gruppoRimuovi-" + gruppo.nome), gruppo.rimuovi ? QString("Rimuovi") : QString());
            auto *riga = cerca(vista.pagina, "gruppo-" + gruppo.nome);
            QVERIFY(riga && riga->isVisible());
            QStringList testi;
            for (auto *figlio : riga->childItems()) {
                if (figlio->isVisible() && figlio->property("text").isValid())
                    testi.append(figlio->property("text").toString());
            }
            if (gruppo.nome == "qt5")
                QCOMPARE(testi, (QStringList{"<b>Programmi Qt 5</b>", "qt5", "circa 180 MB", "qt5-qtbase, qt5-qtdeclarative", gruppo.stato}));
            if (gruppo.nome == "gtk")
                QCOMPARE(testi, (QStringList{"Programmi GTK", "gtk", "gtk2", gruppo.stato}));
        }
    }

    void nomiAccessibiliGruppi()
    {
        QByteArray dati = gruppi;
        QVERIFY(salva("librerie", dati.replace("\"descrizione\":\"Extra\"", "\"descrizione\":\"\"")));
        Vista vista;
        vista.apri();
        QVERIFY(vista.pagina);
        QTRY_COMPARE(vista.finito.size(), 2);

        const struct { QString controllo; QString nome; } attesi[] = {
            {"gruppoInstalla-qt5", "Installa <b>Programmi Qt 5</b>"},
            {"gruppoInstalla-java", "Installa Java"},
            {"gruppoRimuovi-gtk", "Rimuovi Programmi GTK"},
            {"gruppoRimuovi-media", "Rimuovi Multimedia"},
            {"gruppoInstalla-extra", "Installa extra"},
            {"gruppoRimuovi-extra", "Rimuovi extra"}
        };
        for (const auto &atteso : attesi) {
            auto *pulsante = cerca(vista.pagina, atteso.controllo);
            QVERIFY(pulsante && pulsante->isVisible());
            auto *interfaccia = QAccessible::queryAccessibleInterface(pulsante);
            QVERIFY(interfaccia);
            QCOMPARE(interfaccia->text(QAccessible::Name), atteso.nome);
        }
    }

    void nomeAccessibileCodec()
    {
        Vista vista;
        vista.apri();
        QVERIFY(vista.pagina);
        QTRY_COMPARE(vista.finito.size(), 2);
        QCOMPARE(vista.testo("codecCambia"), QStringLiteral("Disattiva"));
        auto *interfaccia = QAccessible::queryAccessibleInterface(cerca(vista.pagina, "codecCambia"));
        QVERIFY(interfaccia);
        QCOMPARE(interfaccia->text(QAccessible::Name), QStringLiteral("Disattiva il codec H.264"));

        const struct { QByteArray stato; QString testo; QString nome; } attesi[] = {
            {"disattivato", "Attiva", "Attiva il codec H.264"},
            {"da-scaricare", "Scarica e attiva", "Scarica e attiva il codec H.264"}
        };
        int lettureAttese = 2;
        for (const auto &atteso : attesi) {
            QVERIFY(salva("codec", codec(atteso.stato)));
            QVERIFY(vista.premi("aggiornaLibrerie"));
            lettureAttese += 2;
            QTRY_COMPARE(vista.finito.size(), lettureAttese);
            QCOMPARE(vista.testo("codecCambia"), atteso.testo);
            QCOMPARE(interfaccia->text(QAccessible::Name), atteso.nome);
        }
    }

    void operazioni_data()
    {
        QTest::addColumn<QString>("pulsante");
        QTest::addColumn<QByteArray>("modifica");
        QTest::addColumn<QByteArray>("errore");
        QTest::newRow("installa") << QString("gruppoInstalla-qt5") << QByteArray("libs\ninstall\nqt5\n") << QByteArray();
        QTest::newRow("rimuovi") << QString("gruppoRimuovi-gtk") << QByteArray("libs\nremove\ngtk\n") << QByteArray();
        QTest::newRow("attiva") << QString("codecCambia") << QByteArray("codec\nenable\n") << QByteArray();
        QTest::newRow("disattiva") << QString("codecCambia") << QByteArray("codec\ndisable\n") << QByteArray();
        QTest::newRow("stderr") << QString("codecCambia") << QByteArray("codec\ndisable\n") << QByteArray("Permesso negato.");
        QTest::newRow("senza-stderr") << QString("codecCambia") << QByteArray("codec\ndisable\n") << QByteArray("");
    }

    void operazioni()
    {
        QFETCH(QString, pulsante);
        QFETCH(QByteArray, modifica);
        QFETCH(QByteArray, errore);
        if (modifica == "codec\nenable\n")
            QVERIFY(salva("codec", codec("da-scaricare")));
        if (!errore.isNull())
            QVERIFY(salva("modifica.errore", errore));
        Vista vista;
        vista.apri();
        QVERIFY(vista.pagina);
        QTRY_COMPARE(vista.finito.size(), 2);
        auto *dialogo = vista.pagina->findChild<QObject *>("confermaLibrerie");
        QVERIFY(dialogo);
        QQmlListReference azioni(dialogo, "customFooterActions");
        QVERIFY(vista.premi(pulsante));
        QTRY_VERIFY(dialogo->property("opened").toBool());
        QCOMPARE(azioni.count(), 2);
        QCOMPARE(azioni.at(0)->property("text").toString(), vista.testo(pulsante));
        QCOMPARE(azioni.at(1)->property("text").toString(), QString("Annulla"));
        QCOMPARE(argomenti(), letture);
        QVERIFY(QMetaObject::invokeMethod(azioni.at(1), "trigger"));
        QTRY_VERIFY(!dialogo->property("visible").toBool());
        QCOMPARE(argomenti(), letture);
        QVERIFY(!vista.comando.occupato());
        QVERIFY(vista.premi(pulsante));
        QTRY_VERIFY(dialogo->property("opened").toBool());
        QVERIFY(QMetaObject::invokeMethod(azioni.at(0), "trigger"));
        const auto attesi = letture + modifica + "--fine--\n";
        QTRY_COMPARE(argomenti(), attesi);
        QVERIFY(vista.comando.operazioneInCorso());
        QVERIFY(!vista.testo("operazioneInCorso").isEmpty());
        QVERIFY(!vista.premi("aggiornaLibrerie"));
        QVERIFY(!vista.premi(pulsante));
        QVERIFY(salva("codec", codec("disattivato")));
        QVERIFY(salva("librerie", "[]"));
        QVERIFY(salva("sblocco"));
        QTRY_COMPARE(vista.finito.size(), 5);
        QCOMPARE(argomenti(), attesi + letture);
        QVERIFY(vista.testo("operazioneInCorso").isEmpty());
        QVERIFY(vista.testo("serveRiavvio").isEmpty());
        QCOMPARE(vista.testo("codecStato"), QString("disattivato"));
        QCOMPARE(vista.testo("esitoLibrerie"), errore.isNull() ? QString(" Operazione completata.")
            : errore.isEmpty() ? QString("Operazione non riuscita (codice 7).") : QString::fromUtf8(errore));
    }

    void erroriLettura_data()
    {
        QTest::addColumn<bool>("leggiCodec");
        QTest::addColumn<QByteArray>("risposta");
        QTest::newRow("codec-stderr") << true << QByteArray();
        QTest::newRow("codec-sintassi") << true << QByteArray("{");
        QTest::newRow("codec-tipo") << true << QByteArray("[]");
        QTest::newRow("librerie-stderr") << false << QByteArray();
        QTest::newRow("librerie-sintassi") << false << QByteArray("[");
        QTest::newRow("librerie-tipo") << false << QByteArray("{}");
    }

    void erroriLettura()
    {
        QFETCH(bool, leggiCodec);
        QFETCH(QByteArray, risposta);
        Vista vista;
        vista.apri();
        QVERIFY(vista.pagina);
        QTRY_COMPARE(vista.finito.size(), 2);
        QVERIFY(salva("codec", codec("disattivato")));
        QVERIFY(salva("librerie", "[]"));
        const QString file = leggiCodec ? "codec" : "librerie";
        QVERIFY(risposta.isNull() ? salva(file + ".errore", "Lettura fallita.\n") : salva(file, risposta));
        QVERIFY(vista.premi("aggiornaLibrerie"));
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(argomenti(), letture.repeated(2));
        QCOMPARE(vista.testo(leggiCodec ? "erroreCodec" : "erroreLibrerie"),
                 risposta.isNull() ? QString("Lettura fallita.") : QString("Risposta di tumas non valida."));
        QVERIFY(vista.testo(leggiCodec ? "erroreLibrerie" : "erroreCodec").isEmpty());
        QCOMPARE(vista.testo("codecStato"), leggiCodec ? QString("attivo") : QString("disattivato"));
        QCOMPARE(vista.testo("gruppoStato-qt5"), leggiCodec ? QString() : QString("non installato"));
    }
};

QTEST_MAIN(TestLibrerie)
#include "tst_librerie.moc"
