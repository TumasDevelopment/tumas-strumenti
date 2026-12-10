#include "comandotumas.h"
#include "modelli.h"
#include "statobenvenuto.h"

#include <QQmlApplicationEngine>
#include <QQmlExpression>
#include <QtTest>

class TestBenvenutoNavigazione : public QObject
{
    Q_OBJECT

private slots:
    void avantiMantieneLePagineSuccessive()
    {
        qmlRegisterType<AppConsigliate>("Tumas.Benvenuto", 1, 0, "AppConsigliate");
        qmlRegisterType<CodaInstallazioni>("Tumas.Benvenuto", 1, 0, "CodaInstallazioni");
        qmlRegisterType<ComandoTumas>("Tumas.Benvenuto", 1, 0, "ComandoTumas");
        qmlRegisterType<ElencoPalette>("Tumas.Benvenuto", 1, 0, "ElencoPalette");
        qmlRegisterType<StatoBenvenuto>("Tumas.Benvenuto", 1, 0, "StatoBenvenuto");

        QQmlApplicationEngine motore;
        motore.load(QUrl(QStringLiteral("qrc:/benvenuto/Main.qml")));
        QCOMPARE(motore.rootObjects().size(), 1);
        auto *pila = motore.rootObjects().constFirst()->property("pageStack").value<QObject *>();
        QVERIFY(pila);
        const auto paginaCorrente = [pila] { return pila->property("currentItem").value<QObject *>(); };

        QObject *iniziale = paginaCorrente();
        QVERIFY(iniziale);
        QCOMPARE(pila->property("depth").toInt(), 1);
        QVERIFY(QMetaObject::invokeMethod(iniziale, "avantiRichiesto"));
        QObject *aspetto = paginaCorrente();
        QVERIFY(aspetto && aspetto != iniziale);
        QVERIFY(QMetaObject::invokeMethod(aspetto, "proseguiRichiesto"));
        QObject *app = paginaCorrente();
        QVERIFY(app && app != aspetto);
        QVERIFY(QMetaObject::invokeMethod(app, "proseguiRichiesto"));
        QObject *finale = paginaCorrente();
        QVERIFY(finale && finale != app);
        QCOMPARE(pila->property("depth").toInt(), 4);

        QVERIFY(QMetaObject::invokeMethod(finale, "indietroRichiesto"));
        QCOMPARE(paginaCorrente(), app);
        QVERIFY(QMetaObject::invokeMethod(app, "indietroRichiesto"));
        QCOMPARE(paginaCorrente(), aspetto);
        QVERIFY(QMetaObject::invokeMethod(aspetto, "indietroRichiesto"));
        QCOMPARE(paginaCorrente(), iniziale);
        QCOMPARE(pila->property("depth").toInt(), 1);

        QVERIFY(QMetaObject::invokeMethod(iniziale, "avantiRichiesto"));
        QVERIFY(QMetaObject::invokeMethod(aspetto, "proseguiRichiesto"));
        QCOMPARE(paginaCorrente(), app);

        // Esegue la stessa azione della scorciatoia Indietro senza dipendere dal focus.
        QQmlExpression indietro(qmlContext(pila), pila, QStringLiteral("goBack(); goBack()"));
        indietro.evaluate();
        QVERIFY2(!indietro.hasError(), qPrintable(indietro.error().toString()));
        QCOMPARE(paginaCorrente(), iniziale);
        QCOMPARE(pila->property("depth").toInt(), 3);

        QVERIFY(QMetaObject::invokeMethod(iniziale, "avantiRichiesto"));
        QCOMPARE(paginaCorrente(), aspetto);
        QCOMPARE(pila->property("depth").toInt(), 3);
    }
};

QTEST_MAIN(TestBenvenutoNavigazione)
#include "tst_benvenuto_navigazione.moc"
