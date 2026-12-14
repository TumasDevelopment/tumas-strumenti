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

bool scriviJson(const QString &percorso, const QByteArray &json)
{
    QFile file(percorso);
    return file.open(QIODevice::WriteOnly) && file.write(json) == json.size() && file.flush();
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
        QVERIFY(stato.errore().startsWith("Risposta di tumas status non valida"));
        verificaAvviata(stato);
        QVERIFY(stato.haAggiornamento());
        QCOMPARE(stato.versioneAggiornamento(), QStringLiteral("0.3.4"));
        QCOMPARE(stato.digestAggiornamento(), QStringLiteral("fedcba987654"));
        QVERIFY(stato.rollback());
        QVERIFY(stato.aggiorna(conAggiornamento));
        QVERIFY(stato.errore().isEmpty());
    }

    void caricaAppConsigliate()
    {
        QTemporaryDir cartella;
        QVERIFY(cartella.isValid());
        const QString percorso = cartella.filePath("app.json");
        const QByteArray app = R"({"id":"a","nome":"A","descrizione":"Prima"})";
        QVERIFY(scriviJson(percorso, "[" + app + R"(,{"id":"b","nome":"B","descrizione":"Seconda"},
            {"id":"c","nome":"C","descrizione":"Terza"}])"));
        AppConsigliate consigliate;
        QSignalSpy cambiamenti(&consigliate, &AppConsigliate::cambiato);
        QVERIFY(consigliate.carica(percorso));
        const QVariantList attese{
            QVariantMap{{"id", "a"}, {"nome", "A"}, {"descrizione", "Prima"}},
            QVariantMap{{"id", "b"}, {"nome", "B"}, {"descrizione", "Seconda"}},
            QVariantMap{{"id", "c"}, {"nome", "C"}, {"descrizione", "Terza"}}
        };
        QCOMPARE(consigliate.elenco(), attese);
        QVERIFY(consigliate.errore().isEmpty());

        const QList<QByteArray> nonValidi{"[", "{}", "null", "[1]", "[" + app + R"(,{"nome":"B","descrizione":"D"}])",
            R"([{"id":"a","descrizione":"D"}])", R"([{"id":"a","nome":"A"}])",
            R"([{"id":"","nome":"A","descrizione":"D"}])", R"([{"id":"a","nome":7,"descrizione":"D"}])"};
        for (const auto &json : nonValidi) {
            QVERIFY(scriviJson(percorso, json));
            QVERIFY2(!consigliate.carica(percorso), json.constData());
            QVERIFY(!consigliate.errore().isEmpty());
            QCOMPARE(consigliate.elenco(), attese);
        }
        QVERIFY(!consigliate.carica(cartella.filePath("assente.json")));
        QVERIFY(!consigliate.errore().isEmpty());
        QCOMPARE(consigliate.elenco(), attese);
        QVERIFY(scriviJson(percorso, "[" + app + "]"));
        QVERIFY(consigliate.carica(percorso));
        QVERIFY(consigliate.errore().isEmpty());
        QCOMPARE(consigliate.elenco(), QVariantList{attese.first()});
        QCOMPARE(cambiamenti.count(), nonValidi.size() + 3);
    }

    void fileAppConsigliate()
    {
        const QString relativo = "../qml/benvenuto/app-consigliate.json";
        QString percorso = QFINDTESTDATA(relativo);
        if (percorso.isEmpty())
            percorso = QFileInfo(QFINDTESTDATA("tst_modelli.cpp")).dir().filePath(relativo);
        AppConsigliate consigliate;
        QVERIFY2(consigliate.carica(percorso), qPrintable(consigliate.errore()));
        const QStringList attesi{"org.libreoffice.LibreOffice", "org.videolan.VLC", "org.gimp.GIMP",
            "org.mozilla.Thunderbird", "org.kde.kdenlive", "com.github.tchx84.Flatseal"};
        const auto elenco = consigliate.elenco();
        QCOMPARE(elenco.size(), attesi.size());
        for (qsizetype i = 0; i < elenco.size(); ++i) {
            const auto app = elenco.at(i).toMap();
            QCOMPARE(app.value("id").toString(), attesi.at(i));
            QVERIFY(!app.value("nome").toString().isEmpty());
            QVERIFY(!app.value("descrizione").toString().isEmpty());
        }
    }

    void codaInstallazioni()
    {
        CodaInstallazioni coda;
        QSignalSpy cambiamenti(&coda, &CodaInstallazioni::cambiato);
        coda.imposta({});
        QCOMPARE(coda.totale(), 0);
        QVERIFY(coda.completata());
        QVERIFY(!coda.inCorso());
        QVERIFY(coda.argomentiCorrenti().isEmpty());
        coda.segnaEsito(0, "");
        QCOMPARE(cambiamenti.count(), 1);
        QVERIFY(coda.esiti().isEmpty());

        coda.imposta({"a", "b", "c"});
        QCOMPARE(coda.totale(), 3);
        QCOMPARE(coda.indice(), 1);
        QCOMPARE(coda.idCorrente(), QStringLiteral("a"));
        QCOMPARE(coda.argomentiCorrenti(), (QStringList{"install", "a", "--yes"}));
        coda.segnaEsito(0, "ignorato");
        QCOMPARE(coda.indice(), 2);
        QCOMPARE(coda.idCorrente(), QStringLiteral("b"));
        coda.segnaEsito(1, " errore di rete\n");
        QCOMPARE(coda.indice(), 3);
        QCOMPARE(coda.idCorrente(), QStringLiteral("c"));
        coda.segnaEsito(0, "");
        QVERIFY(coda.completata());
        QVERIFY(!coda.inCorso());
        const QVariantList esiti{
            QVariantMap{{"id", "a"}, {"riuscita", true}, {"messaggio", ""}},
            QVariantMap{{"id", "b"}, {"riuscita", false}, {"messaggio", "errore di rete"}},
            QVariantMap{{"id", "c"}, {"riuscita", true}, {"messaggio", ""}}
        };
        QCOMPARE(coda.esiti(), esiti);
        QCOMPARE(cambiamenti.count(), 5);

        coda.imposta({"", "a", "", "b", "c", ""});
        QCOMPARE(coda.totale(), 3);
        QVERIFY(!coda.completata());
        QVERIFY(coda.esiti().isEmpty());
        coda.segnaEsito(7, " ");
        QCOMPARE(coda.esiti().first().toMap().value("messaggio").toString(), QStringLiteral("Codice 7."));
        QCOMPARE(coda.argomentiCorrenti(), (QStringList{"install", "b", "--yes"}));
        coda.segnaEsito(0, "");
        QCOMPARE(coda.argomentiCorrenti(), (QStringList{"install", "c", "--yes"}));
    }
};

QTEST_GUILESS_MAIN(TestModelli)
#include "tst_modelli.moc"
