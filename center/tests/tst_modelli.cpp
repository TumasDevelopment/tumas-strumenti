#include "modelli.h"

#include <QtTest>

namespace {
const QString avviata = QString::fromUtf8(
    R"("avviata":{"immagine":"ostree-image-signed:docker://esempio","versione":"0.3.3","digest":"0123456789ab"})");
const QString conAggiornamento = QString::fromUtf8(
    R"({%1,"aggiornamento":{"versione":"0.3.4","digest":"fedcba987654"},"rollback":true})").arg(avviata);

void verificaAvviata(const StatoSistema &stato)
{
    QCOMPARE(stato.immagine(), QStringLiteral("ostree-image-signed:docker://esempio"));
    QCOMPARE(stato.versione(), QStringLiteral("0.3.3"));
    QCOMPARE(stato.digest(), QStringLiteral("0123456789ab"));
}
}

class TestModelli : public QObject
{
    Q_OBJECT

private slots:
    void aggiornamentoPronto()
    {
        StatoSistema stato;
        QVERIFY(stato.aggiorna(conAggiornamento));
        verificaAvviata(stato);
        QVERIFY(stato.haAggiornamento());
        QCOMPARE(stato.versioneAggiornamento(), QStringLiteral("0.3.4"));
        QCOMPARE(stato.digestAggiornamento(), QStringLiteral("fedcba987654"));
        QVERIFY(stato.rollback());
        QVERIFY(stato.errore().isEmpty());
    }

    void nessunAggiornamento_data()
    {
        QTest::addColumn<QString>("json");
        QTest::newRow("nullo") << QString::fromUtf8(R"({%1,"aggiornamento":null,"rollback":false})").arg(avviata);
        QTest::newRow("assente") << QString::fromUtf8(R"({%1,"rollback":false})").arg(avviata);
    }

    void nessunAggiornamento()
    {
        QFETCH(QString, json);
        StatoSistema stato;
        QVERIFY(stato.aggiorna(conAggiornamento));
        QVERIFY(stato.aggiorna(json));
        verificaAvviata(stato);
        QVERIFY(!stato.haAggiornamento());
        QVERIFY(stato.versioneAggiornamento().isEmpty());
        QVERIFY(stato.digestAggiornamento().isEmpty());
        QVERIFY(!stato.rollback());
        QVERIFY(stato.errore().isEmpty());
    }

    void rispostaNonValida_data()
    {
        QTest::addColumn<QString>("json");
        QTest::newRow("sintassi") << QStringLiteral("{");
        QTest::newRow("radice") << QStringLiteral("[]");
        QTest::newRow("avviata-assente") << QString::fromUtf8(R"({"rollback":true})");
        QTest::newRow("avviata-tipo") << QString::fromUtf8(R"({"avviata":{"immagine":false},"rollback":true})");
        QTest::newRow("aggiornamento-tipo") << QString::fromUtf8(R"({%1,"aggiornamento":false,"rollback":true})").arg(avviata);
        QTest::newRow("aggiornamento-dati") << QString::fromUtf8(R"({%1,"aggiornamento":{"versione":"0.3.4"},"rollback":true})").arg(avviata);
        QTest::newRow("rollback-tipo") << QString::fromUtf8(R"({%1,"rollback":"true"})").arg(avviata);
        QTest::newRow("rollback-assente") << QStringLiteral("{%1}").arg(avviata);
    }

    void rispostaNonValida()
    {
        QFETCH(QString, json);
        StatoSistema stato;
        QVERIFY(stato.aggiorna(conAggiornamento));
        QVERIFY(!stato.aggiorna(json));
        QVERIFY(stato.errore().startsWith("Risposta di tumas stato non valida"));
        verificaAvviata(stato);
        QVERIFY(stato.haAggiornamento());
        QCOMPARE(stato.versioneAggiornamento(), QStringLiteral("0.3.4"));
        QCOMPARE(stato.digestAggiornamento(), QStringLiteral("fedcba987654"));
        QVERIFY(stato.rollback());
        QVERIFY(stato.aggiorna(conAggiornamento));
        QVERIFY(stato.errore().isEmpty());
    }
};

QTEST_GUILESS_MAIN(TestModelli)
#include "tst_modelli.moc"
