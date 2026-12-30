#include "comandotumas.h"
#include "modelli.h"
#include "statobenvenuto.h"

#include <QFile>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQmlExpression>
#include <QQmlListReference>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QtTest>

class TestOperazioni : public QObject
{
    Q_OBJECT

    QTemporaryDir directory_;

    static bool scriviFile(const QString &percorso, const QByteArray &contenuto = {})
    {
        QFile file(percorso);
        return file.open(QIODevice::WriteOnly | QIODevice::Truncate)
            && file.write(contenuto) == contenuto.size();
    }

    struct Vista {
        QQmlApplicationEngine motore;
        QQuickWindow *finestra = nullptr;
        ComandoTumas *comando = nullptr;
        QObject *avviso = nullptr;

        void apri(const QUrl &url)
        {
            motore.load(url);
            finestra = qobject_cast<QQuickWindow *>(motore.rootObjects().value(0));
            if (finestra) {
                comando = qobject_cast<ComandoTumas *>(qmlContext(finestra)->objectForName("comandoTumas"));
                avviso = finestra->findChild<QObject *>("avvisoChiusura");
            }
        }
    };

private slots:
    void initTestCase()
    {
        qmlRegisterType<ComandoTumas>("Tumas.Center", 1, 0, "ComandoTumas");
        qmlRegisterType<StatoSistema>("Tumas.Center", 1, 0, "StatoSistema");
        qmlRegisterType<ElencoPalette>("Tumas.Center", 1, 0, "ElencoPalette");
        qmlRegisterType<ElencoApplicazioni>("Tumas.Center", 1, 0, "ElencoApplicazioni");
        qmlRegisterType<AppConsigliate>("Tumas.Benvenuto", 1, 0, "AppConsigliate");
        qmlRegisterType<CodaInstallazioni>("Tumas.Benvenuto", 1, 0, "CodaInstallazioni");
        qmlRegisterType<ComandoTumas>("Tumas.Benvenuto", 1, 0, "ComandoTumas");
        qmlRegisterType<ElencoPalette>("Tumas.Benvenuto", 1, 0, "ElencoPalette");
        qmlRegisterType<StatoBenvenuto>("Tumas.Benvenuto", 1, 0, "StatoBenvenuto");

        QVERIFY(directory_.isValid());
        const auto programma = directory_.filePath("comando-finto");
        QVERIFY(scriviFile(programma, R"(#!/bin/bash
case "$1" in
    status) printf '%s\n' '{"avviata":{"immagine":"esempio","versione":"1","digest":"abc"},"rollback":true}' ;;
    list) printf 'ID\tNome\tVersione\tOrigine\n' ;;
    theme) printf 'tumas-it: chiara e scura\n' ;;
    operazione-finta)
        SECONDS=0
        : > "$TUMAS_OPERAZIONI_PROVA/in-attesa"
        while [ ! -f "$TUMAS_OPERAZIONI_PROVA/sblocco" ]; do
            [ "$SECONDS" -lt 10 ] || exit 124
            # La pipe di QProcess resta aperta, quindi basta l'attesa della read.
            read -r -t 0.02 || :
        done
        ;;
    *) exit 99 ;;
esac
)"));
        QVERIFY(QFile::setPermissions(programma, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma));
        qputenv("TUMAS_OPERAZIONI_PROVA", QFile::encodeName(directory_.path()));
        QGuiApplication::setQuitOnLastWindowClosed(false);
    }

    void init()
    {
        for (const auto &nome : {"sblocco", "in-attesa"}) {
            const auto percorso = directory_.filePath(QString::fromLatin1(nome));
            QVERIFY(!QFile::exists(percorso) || QFile::remove(percorso));
        }
    }

    void chiusura_data()
    {
        QTest::addColumn<QUrl>("url");
        QTest::newRow("center") << QUrl("qrc:/Main.qml");
        QTest::newRow("benvenuto") << QUrl("qrc:/benvenuto/Main.qml");
    }

    void chiusura()
    {
        QFETCH(QUrl, url);
        Vista vista;
        vista.apri(url);
        QVERIFY(vista.finestra && vista.comando && vista.avviso);
        QTRY_VERIFY(vista.finestra->isVisible());
        QTRY_VERIFY(!vista.comando->occupato());
        QVERIFY(vista.finestra->close());
        QTRY_VERIFY(!vista.finestra->isVisible());
        QVERIFY(!vista.avviso->property("visible").toBool());
        vista.finestra->show();

        QQmlListReference azioni(vista.avviso, "customFooterActions");
        QVERIFY(azioni.canCount() && azioni.canAt());
        QCOMPARE(azioni.count(), 2);
        QCOMPARE(azioni.at(0)->property("text").toString(), QStringLiteral("Resta"));
        QCOMPARE(azioni.at(1)->property("text").toString(), QStringLiteral("Chiudi comunque"));

        const auto attesa = directory_.filePath("in-attesa");
        const auto sblocco = directory_.filePath("sblocco");
        QSignalSpy finito(vista.comando, &ComandoTumas::finito);
        vista.comando->esegui({"operazione-finta"}, vista.comando->timeoutOperazione());
        QTRY_VERIFY(QFile::exists(attesa));
        QVERIFY(!vista.finestra->close());
        QTRY_VERIFY(vista.avviso->property("opened").toBool());
        QVERIFY(vista.finestra->isVisible());

        QVERIFY(QMetaObject::invokeMethod(azioni.at(0), "trigger"));
        QTRY_VERIFY(!vista.avviso->property("visible").toBool());
        QVERIFY(vista.finestra->isVisible());
        QVERIFY(vista.comando->operazioneInCorso());
        QVERIFY(!vista.finestra->close());
        QTRY_VERIFY(vista.avviso->property("opened").toBool());

        QVERIFY(scriviFile(sblocco));
        QTRY_COMPARE(finito.size(), 1);
        QCOMPARE(finito.first().at(0).toInt(), 0);
        QTRY_VERIFY(!vista.avviso->property("visible").toBool());
        QVERIFY(vista.finestra->isVisible());

        QVERIFY(QFile::remove(attesa));
        QVERIFY(QFile::remove(sblocco));
        vista.comando->esegui({"operazione-finta"}, vista.comando->timeoutOperazione());
        QTRY_VERIFY(QFile::exists(attesa));
        QVERIFY(!vista.finestra->close());
        QTRY_VERIFY(vista.avviso->property("opened").toBool());
        QVERIFY(QMetaObject::invokeMethod(azioni.at(1), "trigger"));
        QTRY_VERIFY(!vista.finestra->isVisible());
        QVERIFY(vista.comando->operazioneInCorso());
        QVERIFY(scriviFile(sblocco));
        QTRY_COMPARE(finito.size(), 2);
        QCOMPARE(finito.last().at(0).toInt(), 0);
    }

    void chiusuraConCodaInCorso()
    {
        Vista vista;
        vista.apri(QUrl("qrc:/benvenuto/Main.qml"));
        QVERIFY(vista.finestra && vista.comando && vista.avviso);
        auto *coda = qobject_cast<CodaInstallazioni *>(
            qmlContext(vista.finestra)->objectForName("codaInstallazioni"));
        QVERIFY(coda);
        coda->imposta({"org.example.App"});
        QVERIFY(coda->inCorso());
        QVERIFY(!vista.comando->occupato());
        QVERIFY(!vista.finestra->close());
        QTRY_VERIFY(vista.avviso->property("opened").toBool());
        coda->segnaEsito(0, {});
        QTRY_VERIFY(!vista.avviso->property("visible").toBool());
        QVERIFY(vista.finestra->isVisible());
    }

    void messaggioInCorso_data()
    {
        QTest::addColumn<QString>("idPagina");
        QTest::newRow("aggiornamenti") << QString("aggiornamenti");
        QTest::newRow("applicazioni") << QString("applicazioni");
        QTest::newRow("aspetto") << QString("aspetto");
    }

    void messaggioInCorso()
    {
        QFETCH(QString, idPagina);
        Vista vista;
        vista.apri(QUrl("qrc:/Main.qml"));
        QVERIFY(vista.finestra && vista.comando);
        QTRY_VERIFY(!vista.comando->occupato());

        auto *contesto = qmlContext(vista.finestra);
        auto *pagina = contesto->objectForName(idPagina);
        QVERIFY(pagina);
        QQmlExpression mostra(contesto, vista.finestra, QString("mostraPagina(%1)").arg(idPagina));
        mostra.evaluate();
        QVERIFY2(!mostra.hasError(), qPrintable(mostra.error().toString()));
        QTRY_VERIFY(!pagina->property("letturaRichiesta").toBool() && !vista.comando->occupato());
        auto *messaggio = pagina->findChild<QQuickItem *>("operazioneInCorso");
        QVERIFY(messaggio);
        QTRY_VERIFY(!messaggio->isVisible());

        QSignalSpy finito(vista.comando, &ComandoTumas::finito);
        vista.comando->esegui({"operazione-finta"}, vista.comando->timeoutOperazione());
        QTRY_VERIFY(QFile::exists(directory_.filePath("in-attesa")));
        QTRY_VERIFY(messaggio->isVisible());
        QVERIFY(scriviFile(directory_.filePath("sblocco")));
        QTRY_COMPARE(finito.size(), 1);
        QCOMPARE(finito.first().at(0).toInt(), 0);
        QTRY_VERIFY(!messaggio->isVisible());
    }
};

QTEST_MAIN(TestOperazioni)
#include "tst_operazioni.moc"
