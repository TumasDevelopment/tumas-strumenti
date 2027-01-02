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

    static void verificaFocusConferma(const QString &idPagina, const QString &nomeConferma,
                                      bool disattivaPulsante)
    {
        Vista vista;
        vista.apri(QUrl("qrc:/Main.qml"));
        QVERIFY(vista.finestra && vista.comando);
        vista.finestra->requestActivate();
        QVERIFY(QTest::qWaitForWindowActive(vista.finestra));

        auto *contesto = qmlContext(vista.finestra);
        auto *sistema = qobject_cast<QQuickItem *>(contesto->objectForName("sistema"));
        auto *pagina = qobject_cast<QQuickItem *>(contesto->objectForName(idPagina));
        QVERIFY(sistema && pagina);
        QTRY_VERIFY(vista.finestra->activeFocusItem()
                    && (sistema->hasActiveFocus() || sistema->isAncestorOf(vista.finestra->activeFocusItem())));

        QQmlExpression mostra(contesto, vista.finestra, QString("mostraPagina(%1)").arg(idPagina));
        mostra.evaluate();
        QVERIFY2(!mostra.hasError(), qPrintable(mostra.error().toString()));
        const auto paginaDisponibile = [pagina] {
            // In Compat, disponibile richiede anche che la coda delle letture sia vuota.
            const auto disponibile = pagina->property("disponibile");
            return !disponibile.isValid() || disponibile.toBool();
        };
        QTRY_VERIFY(pagina->isVisible() && !pagina->property("letturaRichiesta").toBool()
                    && !pagina->property("elencoRichiesto").toBool()
                    && pagina->property("operazione").toString().isEmpty()
                    && !vista.comando->occupato() && paginaDisponibile());

        QQuickItem *pulsante = nullptr;
        if (idPagina == "applicazioni") {
            auto *campo = pagina->findChild<QObject *>("campoId");
            QVERIFY(campo && campo->setProperty("text", QStringLiteral("org.example.App")));
            pulsante = pagina->findChild<QQuickItem *>("installaDaId");
        } else {
            for (auto *elemento : pagina->findChildren<QQuickItem *>()) {
                if (elemento->inherits("QQuickButton") && elemento->isVisible()
                        && elemento->isEnabled() && elemento->activeFocusOnTab()) {
                    pulsante = elemento;
                    break;
                }
            }
        }
        QVERIFY(pulsante && pulsante->isVisible() && pulsante->isEnabled());
        pulsante->forceActiveFocus(Qt::TabFocusReason);
        QTRY_COMPARE(vista.finestra->activeFocusItem(), pulsante);

        int numeroConferme = 0;
        auto *conferma = nomeConferma == "avvisoChiusura" ? vista.avviso : nullptr;
        for (auto *figlio : pagina->findChildren<QObject *>()) {
            const auto *meta = figlio->metaObject();
            if (meta->indexOfProperty("customFooterActions") < 0 || meta->indexOfProperty("opened") < 0)
                continue;
            ++numeroConferme;
            if (figlio->objectName() == nomeConferma)
                conferma = figlio;
        }
        QCOMPARE(numeroConferme, idPagina == "compat" ? 2 : 1);
        QVERIFY(conferma);
        QVERIFY(QMetaObject::invokeMethod(conferma, "open"));
        QTRY_VERIFY(conferma->property("opened").toBool());
        QVERIFY(!pulsante->hasActiveFocus());

        if (disattivaPulsante) {
            QVERIFY(QMetaObject::invokeMethod(conferma, "close"));
            QVERIFY(conferma->property("visible").toBool());
            pulsante->setEnabled(false);
            QVERIFY(!pulsante->isEnabled());
        } else {
            QTest::keyClick(vista.finestra, Qt::Key_Escape);
        }
        QTRY_VERIFY(!conferma->property("visible").toBool());

        if (disattivaPulsante) {
            auto *attivo = vista.finestra->activeFocusItem();
            QVERIFY(attivo && attivo->isVisible());
            QVERIFY(attivo != sistema && !sistema->isAncestorOf(attivo));
            pulsante->setEnabled(true);
        }
        QTRY_COMPARE(vista.finestra->activeFocusItem(), pulsante);
        QVERIFY(!sistema->hasActiveFocus() && !sistema->isAncestorOf(vista.finestra->activeFocusItem()));
    }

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

    void focusDopoConferma_data()
    {
        QTest::addColumn<QString>("idPagina");
        QTest::addColumn<QString>("nomeConferma");
        QTest::newRow("aggiornamenti") << QString("aggiornamenti") << QString();
        QTest::newRow("applicazioni") << QString("applicazioni") << QString();
        QTest::newRow("compat") << QString("compat") << QString("confermaCompat");
        QTest::newRow("componente") << QString("compat") << QString("confermaComponente");
        QTest::newRow("librerie") << QString("librerie") << QString("confermaLibrerie");
        QTest::newRow("migra") << QString("migra") << QString("confermaCopia");
        QTest::newRow("avvisoChiusura") << QString("applicazioni") << QString("avvisoChiusura");
    }

    void focusDopoConferma()
    {
        QFETCH(QString, idPagina);
        QFETCH(QString, nomeConferma);
        verificaFocusConferma(idPagina, nomeConferma, false);
    }

    void focusDopoConfermaConPulsanteDisattivato()
    {
        verificaFocusConferma(QString("applicazioni"), QString(), true);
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
