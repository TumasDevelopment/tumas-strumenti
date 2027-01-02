#include "tastoinvio.h"

#include <QPointer>
#include <QQmlApplicationEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QtTest>

class TestTastoInvio : public QObject
{
    Q_OBJECT

private slots:
    void initTestCase()
    {
        motore.loadData(R"(
            import QtQuick
            import QtQuick.Controls

            Window {
                width: 320
                height: 320
                visible: true

                Column {
                    id: comandi
                    objectName: "comandi"
                    property int invii: 0
                    Keys.onReturnPressed: invii++
                    Button { objectName: "pulsante"; text: "Avanti" }
                    Button { objectName: "disabilitato"; enabled: false }
                    CheckBox { objectName: "casella" }
                    RadioButton { objectName: "radio" }
                    TextField { objectName: "campo" }
                }

                Component {
                    id: modello
                    Button {
                        objectName: "temporaneo"
                        onClicked: destroy()
                    }
                }
                Component.onCompleted: modello.createObject(comandi)
            }
        )");
        QCOMPARE(motore.rootObjects().size(), 1);
        finestra = qobject_cast<QQuickWindow *>(motore.rootObjects().constFirst());
        QVERIFY(finestra);
        finestra->requestActivate();
        QVERIFY(QTest::qWaitForWindowActive(finestra));
    }

    void invioSenzaFiltro()
    {
        auto *pulsante = finestra->findChild<QQuickItem *>(QStringLiteral("pulsante"));
        QVERIFY(pulsante);
        pulsante->forceActiveFocus();
        QCOMPARE(finestra->activeFocusItem(), pulsante);
        QSignalSpy pressioni(pulsante, SIGNAL(clicked()));
        QVERIFY(pressioni.isValid());

        QTest::keyClick(finestra, Qt::Key_Return);
        QCOMPARE(pressioni.size(), 0);
    }

    void pulsanteConFiltro_data()
    {
        QTest::addColumn<Qt::Key>("tasto");
        QTest::addColumn<Qt::KeyboardModifiers>("modificatori");
        QTest::addColumn<bool>("ripetizione");
        QTest::addColumn<int>("attese");

        QTest::newRow("invio") << Qt::Key_Return << Qt::KeyboardModifiers{} << false << 1;
        QTest::newRow("tastierino") << Qt::Key_Enter << Qt::KeyboardModifiers(Qt::KeypadModifier) << false << 1;
        QTest::newRow("spazio") << Qt::Key_Space << Qt::KeyboardModifiers{} << false << 1;
        QTest::newRow("lettera") << Qt::Key_A << Qt::KeyboardModifiers{} << false << 0;
        QTest::newRow("ctrl") << Qt::Key_Return << Qt::KeyboardModifiers(Qt::ControlModifier) << false << 0;
        QTest::newRow("alt") << Qt::Key_Return << Qt::KeyboardModifiers(Qt::AltModifier) << false << 0;
        QTest::newRow("maiusc") << Qt::Key_Return << Qt::KeyboardModifiers(Qt::ShiftModifier) << false << 0;
        QTest::newRow("ripetizione") << Qt::Key_Return << Qt::KeyboardModifiers{} << true << 0;
    }

    void pulsanteConFiltro()
    {
        QFETCH(Qt::Key, tasto);
        QFETCH(Qt::KeyboardModifiers, modificatori);
        QFETCH(bool, ripetizione);
        QFETCH(int, attese);

        TastoInvio filtro;
        qApp->installEventFilter(&filtro);
        auto *pulsante = finestra->findChild<QQuickItem *>(QStringLiteral("pulsante"));
        QVERIFY(pulsante);
        pulsante->forceActiveFocus();
        QCOMPARE(finestra->activeFocusItem(), pulsante);
        QSignalSpy pressioni(pulsante, SIGNAL(clicked()));
        QVERIFY(pressioni.isValid());

        if (ripetizione) {
            QKeyEvent evento(QEvent::KeyPress, tasto, modificatori, QString(), true);
            QCoreApplication::sendEvent(finestra, &evento);
        } else {
            QTest::keyClick(finestra, tasto, modificatori);
        }
        QCOMPARE(pressioni.size(), attese);
    }

    void pulsanteDisabilitato()
    {
        TastoInvio filtro;
        qApp->installEventFilter(&filtro);
        auto *pulsante = finestra->findChild<QQuickItem *>(QStringLiteral("disabilitato"));
        QVERIFY(pulsante);
        QVERIFY(!pulsante->isEnabled());
        pulsante->forceActiveFocus();
        QSignalSpy pressioni(pulsante, SIGNAL(clicked()));
        QVERIFY(pressioni.isValid());

        QTest::keyClick(finestra, Qt::Key_Return);
        QCOMPARE(pressioni.size(), 0);
    }

    void selezioneInvariata_data()
    {
        QTest::addColumn<QString>("nome");
        QTest::newRow("casella") << QStringLiteral("casella");
        QTest::newRow("radio") << QStringLiteral("radio");
    }

    void selezioneInvariata()
    {
        QFETCH(QString, nome);

        TastoInvio filtro;
        qApp->installEventFilter(&filtro);
        auto *elemento = finestra->findChild<QQuickItem *>(nome);
        QVERIFY(elemento);
        elemento->forceActiveFocus();
        QCOMPARE(finestra->activeFocusItem(), elemento);
        QCOMPARE(elemento->property("checked"), QVariant(false));
        QSignalSpy cambiamenti(elemento, SIGNAL(checkedChanged()));
        QVERIFY(cambiamenti.isValid());

        QTest::keyClick(finestra, Qt::Key_Return);
        QCOMPARE(cambiamenti.size(), 0);
    }

    void invioNelCampo()
    {
        TastoInvio filtro;
        qApp->installEventFilter(&filtro);
        auto *campo = finestra->findChild<QQuickItem *>(QStringLiteral("campo"));
        auto *pulsante = finestra->findChild<QQuickItem *>(QStringLiteral("pulsante"));
        QVERIFY(campo && pulsante);
        campo->forceActiveFocus();
        QCOMPARE(finestra->activeFocusItem(), campo);
        QSignalSpy conferme(campo, SIGNAL(accepted()));
        QSignalSpy pressioni(pulsante, SIGNAL(clicked()));
        QVERIFY(conferme.isValid() && pressioni.isValid());

        QTest::keyClick(finestra, Qt::Key_Return);
        QCOMPARE(conferme.size(), 1);
        QCOMPARE(pressioni.size(), 0);
    }

    void invioAllaPressione()
    {
        TastoInvio filtro;
        qApp->installEventFilter(&filtro);
        auto *pulsante = finestra->findChild<QQuickItem *>(QStringLiteral("pulsante"));
        QVERIFY(pulsante);
        pulsante->forceActiveFocus();
        QCOMPARE(finestra->activeFocusItem(), pulsante);
        QSignalSpy pressioni(pulsante, SIGNAL(clicked()));
        QVERIFY(pressioni.isValid());

        QTest::keyPress(finestra, Qt::Key_Return);
        QCOMPARE(pressioni.size(), 1);
        QTest::keyRelease(finestra, Qt::Key_Return);
        QCOMPARE(pressioni.size(), 1);
    }

    void invioConsumato()
    {
        auto *comandi = finestra->findChild<QQuickItem *>(QStringLiteral("comandi"));
        auto *pulsante = finestra->findChild<QQuickItem *>(QStringLiteral("pulsante"));
        QVERIFY(comandi && pulsante);
        pulsante->forceActiveFocus();
        QCOMPARE(finestra->activeFocusItem(), pulsante);
        QSignalSpy pressioni(pulsante, SIGNAL(clicked()));
        QVERIFY(pressioni.isValid());

        QVERIFY(comandi->setProperty("invii", 0));
        QTest::keyClick(finestra, Qt::Key_Return);
        QCOMPARE(comandi->property("invii"), QVariant(1));
        QCOMPARE(pressioni.size(), 0);

        TastoInvio filtro;
        qApp->installEventFilter(&filtro);
        QVERIFY(comandi->setProperty("invii", 0));
        QTest::keyClick(finestra, Qt::Key_Return);
        QCOMPARE(pressioni.size(), 1);
        QCOMPARE(comandi->property("invii"), QVariant(0));

        QVERIFY(comandi->setProperty("invii", 0));
        pressioni.clear();
        QKeyEvent evento(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier, QString(), true);
        QCoreApplication::sendEvent(finestra, &evento);
        QCOMPARE(pressioni.size(), 0);
        QCOMPARE(comandi->property("invii"), QVariant(0));
    }

    void invioSenzaElementoAttivo()
    {
        QQuickWindow finestraVuota;
        QVERIFY(!finestraVuota.activeFocusItem());
        QKeyEvent evento(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier);
        TastoInvio filtro;
        QVERIFY(!filtro.eventFilter(&finestraVuota, &evento));
    }

    void pulsanteSiDistrugge()
    {
        TastoInvio filtro;
        qApp->installEventFilter(&filtro);
        QPointer<QQuickItem> pulsante = finestra->findChild<QQuickItem *>(QStringLiteral("temporaneo"));
        QVERIFY(pulsante);
        pulsante->forceActiveFocus();
        QCOMPARE(finestra->activeFocusItem(), pulsante.data());
        QTest::failOnWarning(QRegularExpression(QStringLiteral(".*")));

        QTest::keyClick(finestra, Qt::Key_Return);
        QTRY_VERIFY(pulsante.isNull());
    }

private:
    QQmlApplicationEngine motore;
    QQuickWindow *finestra = nullptr;
};

QTEST_MAIN(TestTastoInvio)
#include "tst_tastoinvio.moc"
