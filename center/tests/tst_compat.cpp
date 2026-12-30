#include "comandotumas.h"

#include <QFile>
#include <QQmlApplicationEngine>
#include <QQmlListReference>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScopeGuard>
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
const QByteArray dualbootValido = R"({
    "windows":true,"ntfs":[
        {"percorso":"/dev/esempio1","etichetta":null,"dimensione":"123,4 GiB","montaggio":null},
        {"percorso":"/dev/esempio2","etichetta":"<b>Archivio</b>","dimensione":"60,0 GiB","montaggio":"/mnt/esempio"}],
    "bitlocker":[{"percorso":"/dev/esempio3","dimensione":"50,0 GiB"}],"orologio_locale":false
})";
const QByteArray vmValida = R"({
    "virtualizzazione":true,"kvm":true,"ram_byte":17179869184,"ram_livello":"consigliata",
    "spazio_libero_byte":107374182400,
    "programmi":{"winboat":true,"podman":true,"podman_compose":true,"freerdp":true},"pronto":true,"mancanti":[]
})";
const QByteArray argomentiAttesi =
    "compat\nstatus\n--json\n--fine--\ncompat\nlist\n--json\n--fine--\n"
    "compat\ndualboot\n--json\n--fine--\ncompat\nvm\n--json\n--fine--\n";
const struct {
    const char *comando;
    const char *errore;
    const char *campo;
} letture[] = {
    {"status", "erroreStato", "statoWine"},
    {"list", "erroreElenco", "programma-Esempio Uno"},
    {"dualboot", "erroreDualboot", "statoWindows"},
    {"vm", "erroreVm", "prontoVm"}
};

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

bool premi(QQuickItem *pagina, const QString &nome)
{
    auto *pulsante = cercaControllo(pagina, nome);
    return pulsante && pulsante->isVisible() && pulsante->isEnabled()
        && QMetaObject::invokeMethod(pulsante, "clicked");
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

    bool salva(const QString &nome, const QByteArray &contenuto = {})
    {
        return scriviFile(directory_.filePath(nome), contenuto);
    }

private slots:
    void initTestCase()
    {
        QVERIFY(directory_.isValid());
        const auto programma = directory_.filePath("comando-finto");
        QVERIFY(scriviFile(programma, R"sh(#!/bin/bash
cd "$TUMAS_COMPAT_PROVA" || exit 99
printf '%s\n' "$@" '--fine--' >> argomenti
[ "$#" -eq 3 ] || exit 99
case "$1" in
    compat)
        [ "$3" = --json ] || exit 99
        case "$2" in
            status|list|dualboot|vm) risposta=$2 ;;
            *) exit 99 ;;
        esac
        cat "$risposta"
        ;;
    install)
        [ "$3" = --yes ] || exit 99
        case "$2" in
            com.usebottles.bottles|com.valvesoftware.Steam|com.heroicgameslauncher.hgl) risposta=install ;;
            *) exit 99 ;;
        esac
        SECONDS=0
        while [ ! -f sblocco ]; do
            [ "$SECONDS" -lt 10 ] || exit 124
            read -r -t 0.02 || :
        done
        ;;
    *) exit 99 ;;
esac
cat "$risposta.stderr" >&2
exit "$(cat "$risposta.codice")"
)sh"));
        QVERIFY(QFile::setPermissions(programma, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
        qputenv("TUMAS_COMANDO", QFile::encodeName(programma));
        qputenv("TUMAS_COMPAT_PROVA", QFile::encodeName(directory_.path()));
    }

    void init()
    {
        const auto sblocco = directory_.filePath("sblocco");
        QVERIFY(!QFile::exists(sblocco) || QFile::remove(sblocco));
        QVERIFY(salva("argomenti"));
        for (const QString nome : {"status", "list", "dualboot", "vm", "install"}) {
            QVERIFY(salva(nome + ".stderr"));
            QVERIFY(salva(nome + ".codice", "0"));
        }
        QVERIFY(salva("status", statoValido));
        QVERIFY(salva("list", elencoValido));
        QVERIFY(salva("dualboot", dualbootValido));
        QVERIFY(salva("vm", vmValida));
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
        QTRY_COMPARE(vista.finito.size(), 4);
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
        QTRY_COMPARE(vista.finito.size(), 4);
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
        QTRY_COMPARE(vista.finito.size(), 8);
        QCOMPARE(argomenti(), argomentiAttesi.repeated(2));
    }

    void statoFallito()
    {
        QVERIFY(salva("status.stderr", "Lettura dello stato fallita.\n"));
        QVERIFY(salva("status.codice", "1"));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(vista.finito.first().at(0).toInt(), 1);
        QCOMPARE(testo(pagina, "erroreStato"), QString("Lettura dello stato fallita."));
        QCOMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
        QCOMPARE(argomenti(), argomentiAttesi);
        QVERIFY(pagina->property("operazione").toString().isEmpty());
        for (const auto *nome : {"installa-bottles", "installa-steam", "installa-heroic"})
            QVERIFY(testo(pagina, nome).isEmpty());
    }

    void jsonNonValido_data()
    {
        QTest::addColumn<QString>("lettura");
        QTest::addColumn<QByteArray>("risposta");
        QTest::newRow("stato-sintassi") << QString("status") << QByteArray("{");
        QTest::newRow("stato-tipo") << QString("status") << QByteArray("[]");
        QTest::newRow("elenco-sintassi") << QString("list") << QByteArray("[");
        QTest::newRow("elenco-tipo") << QString("list") << QByteArray("{}");
        QTest::newRow("dualboot-sintassi") << QString("dualboot") << QByteArray("{");
        QTest::newRow("dualboot-tipo") << QString("dualboot") << QByteArray("{}");
        QTest::newRow("vm-sintassi") << QString("vm") << QByteArray("{");
        QTest::newRow("vm-tipo") << QString("vm") << QByteArray("{}");
    }

    void jsonNonValido()
    {
        QFETCH(QString, lettura);
        QFETCH(QByteArray, risposta);
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(testo(pagina, "statoWine"), QString("Wine: wine-10.0"));
        QCOMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
        QVERIFY(scriviFile(directory_.filePath(lettura), risposta));
        auto *aggiorna = cercaControllo(pagina, "aggiornaCompat");
        QVERIFY(aggiorna && aggiorna->isEnabled());
        QVERIFY(QMetaObject::invokeMethod(aggiorna, "clicked"));
        QTRY_COMPARE(vista.finito.size(), 8);
        for (const auto &sezione : letture) {
            QCOMPARE(testo(pagina, sezione.errore), lettura == sezione.comando
                ? QString("Risposta di tumas non valida.") : QString());
            if (lettura != sezione.comando)
                QVERIFY(!testo(pagina, sezione.campo).isEmpty());
        }
        QCOMPARE(testo(pagina, "statoWine"), QString("Wine: wine-10.0"));
        QCOMPARE(testo(pagina, "programma-Esempio Uno"), QString("Esempio Uno"));
        QCOMPARE(argomenti(), argomentiAttesi.repeated(2));
        QVERIFY(pagina->property("operazione").toString().isEmpty());
    }

    void datiDualbootEVm()
    {
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QVERIFY(testo(pagina, "statoWindows").isEmpty());
        QVERIFY(testo(pagina, "prontoVm").isEmpty());
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(testo(pagina, "statoWindows"), QString("Windows: rilevato"));
        QCOMPARE(testo(pagina, "statoOrologio"), QString("Orologio: UTC"));
        QCOMPARE(testo(pagina, "partizioniNtfs"),
                 QString("NTFS: \n/dev/esempio1 — senza etichetta — 123,4 GiB — non montata\n"
                         "/dev/esempio2 — <b>Archivio</b> — 60,0 GiB — montata in /mnt/esempio"));
        QCOMPARE(testo(pagina, "partizioniBitlocker"), QString("BitLocker: \n/dev/esempio3 — 50,0 GiB"));
        QVERIFY(testo(pagina, "consiglioOrologio").contains("timedatectl set-local-rtc 1"));
        QVERIFY(testo(pagina, "consiglioAvvioRapido").contains("Disattiva l'Avvio rapido"));
        QVERIFY(testo(pagina, "consiglioBitlocker").contains("Dolphin con la password o la chiave di ripristino"));
        QCOMPARE(testo(pagina, "prontoVm"), QString("Pronto per Windows in macchina virtuale: sì"));
        QCOMPARE(testo(pagina, "statoVirtualizzazione"), QString("Virtualizzazione: attiva"));
        QCOMPARE(testo(pagina, "statoKvm"), QString("KVM: disponibile"));
        QCOMPARE(testo(pagina, "statoRam"),
                 QString("RAM: %1 GiB (consigliata)").arg(QLocale().toString(16.0, 'f', 1)));
        QCOMPARE(testo(pagina, "statoSpazio"),
                 QString("Spazio libero: %1 GiB").arg(QLocale().toString(100.0, 'f', 1)));
        QCOMPARE(testo(pagina, "programmiVm"),
                 QString("WinBoat: presente\nPodman: presente\npodman-compose: presente\nFreeRDP: presente"));
        auto *area = pagina->property("flickable").value<QQuickItem *>();
        QVERIFY(area);
        QTRY_VERIFY(area->property("contentWidth").toReal() <= area->width());
    }

    void datiSconosciuti()
    {
        QVERIFY(salva("dualboot", R"({"windows":null,"orologio_locale":null,"ntfs":null,"bitlocker":null})"));
        QVERIFY(salva("vm", R"({
            "virtualizzazione":null,"kvm":true,"ram_byte":null,"ram_livello":null,"spazio_libero_byte":null,
            "programmi":{"winboat":true,"podman":true,"podman_compose":true,"freerdp":true},
            "pronto":false,"mancanti":["virtualizzazione","ram","spazio"]
        })"));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(testo(pagina, "statoWindows"), QString("Windows: sconosciuto"));
        QCOMPARE(testo(pagina, "statoOrologio"), QString("Orologio: sconosciuto"));
        QCOMPARE(testo(pagina, "partizioniNtfs"), QString("NTFS: sconosciute"));
        QCOMPARE(testo(pagina, "partizioniBitlocker"), QString("BitLocker: sconosciute"));
        QCOMPARE(testo(pagina, "statoVirtualizzazione"), QString("Virtualizzazione: sconosciuta"));
        QCOMPARE(testo(pagina, "statoRam"), QString("RAM: sconosciuta"));
        QCOMPARE(testo(pagina, "statoSpazio"), QString("Spazio libero: sconosciuto"));
        for (const auto *nome : {"consiglioOrologio", "consiglioAvvioRapido", "consiglioBitlocker"})
            QVERIFY(testo(pagina, nome).isEmpty());
    }

    void consiglioOrologio_data()
    {
        QTest::addColumn<QByteArray>("windows");
        QTest::addColumn<QByteArray>("orologio");
        const QList<QByteArray> valori{"true", "false", "null"};
        for (const auto &windows : valori) {
            for (const auto &orologio : valori)
                QTest::newRow((windows + "-" + orologio).constData()) << windows << orologio;
        }
    }

    void consiglioOrologio()
    {
        QFETCH(QByteArray, windows);
        QFETCH(QByteArray, orologio);
        QVERIFY(salva("dualboot", "{\"windows\":" + windows + ",\"orologio_locale\":" + orologio
                      + ",\"ntfs\":[],\"bitlocker\":[]}"));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(testo(pagina, "consiglioOrologio").contains("timedatectl set-local-rtc 1"),
                 windows == "true" && orologio == "false");
        if (windows == "false")
            QCOMPARE(testo(pagina, "statoWindows"), QString("Windows: non rilevato"));
        if (orologio == "true")
            QCOMPARE(testo(pagina, "statoOrologio"), QString("Orologio: ora locale"));
        QCOMPARE(testo(pagina, "partizioniNtfs"), QString("NTFS: nessuna"));
        QCOMPARE(testo(pagina, "partizioniBitlocker"), QString("BitLocker: nessuna"));
        QVERIFY(testo(pagina, "consiglioAvvioRapido").isEmpty());
        QVERIFY(testo(pagina, "consiglioBitlocker").isEmpty());
    }

    void avvisi()
    {
        QVERIFY(salva("dualboot.stderr", "Avviso: lettura dei dischi incompleta.\n"));
        QVERIFY(salva("vm.stderr", "Avviso: lettura dei requisiti incompleta.\n"));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(testo(pagina, "avvisoDualboot"), QString("Avviso: lettura dei dischi incompleta."));
        QCOMPARE(testo(pagina, "avvisoVm"), QString("Avviso: lettura dei requisiti incompleta."));
        QVERIFY(!testo(pagina, "statoWindows").isEmpty());
        QVERIFY(!testo(pagina, "prontoVm").isEmpty());
        QVERIFY(testo(pagina, "erroreDualboot").isEmpty());
        QVERIFY(testo(pagina, "erroreVm").isEmpty());
        QVERIFY(salva("dualboot.stderr"));
        QVERIFY(salva("vm.stderr"));
        QVERIFY(premi(pagina, "aggiornaCompat"));
        QTRY_COMPARE(vista.finito.size(), 8);
        QVERIFY(testo(pagina, "avvisoDualboot").isEmpty());
        QVERIFY(testo(pagina, "avvisoVm").isEmpty());
    }

    void letturaFallita_data()
    {
        QTest::addColumn<QString>("lettura");
        QTest::addColumn<bool>("jsonNonValido");
        for (const auto &sezione : letture) {
            QTest::addRow("%s-codice", sezione.comando) << QString(sezione.comando) << false;
            QTest::addRow("%s-json", sezione.comando) << QString(sezione.comando) << true;
        }
    }

    void letturaFallita()
    {
        QFETCH(QString, lettura);
        QFETCH(bool, jsonNonValido);
        QFile risposta(directory_.filePath(lettura));
        QVERIFY(risposta.open(QIODevice::ReadOnly));
        const auto originale = risposta.readAll();
        risposta.close();
        if (jsonNonValido) {
            QVERIFY(salva(lettura, "{"));
        } else {
            QVERIFY(salva(lettura + ".codice", "7"));
            QVERIFY(salva(lettura + ".stderr", "Lettura fallita.\n"));
        }
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(argomenti(), argomentiAttesi);
        for (const auto &sezione : letture) {
            const bool fallita = lettura == sezione.comando;
            const QString errore = jsonNonValido ? "Risposta di tumas non valida." : "Lettura fallita.";
            QCOMPARE(testo(pagina, sezione.errore), fallita ? errore : QString());
            QCOMPARE(testo(pagina, sezione.campo).isEmpty(), fallita);
        }
        QVERIFY(salva(lettura, originale));
        QVERIFY(salva(lettura + ".codice", "0"));
        QVERIFY(salva(lettura + ".stderr"));
        QVERIFY(premi(pagina, "aggiornaCompat"));
        QTRY_COMPARE(vista.finito.size(), 8);
        QCOMPARE(argomenti(), argomentiAttesi.repeated(2));
        for (const auto &sezione : letture) {
            QVERIFY(testo(pagina, sezione.errore).isEmpty());
            QVERIFY(!testo(pagina, sezione.campo).isEmpty());
        }
    }

    void avvioFallito()
    {
        Vista vista;
        QSignalSpy fallito(&vista.comando, &ComandoTumas::fallito);
        const auto programma = qgetenv("TUMAS_COMANDO");
        const auto ripristina = qScopeGuard([programma] { qputenv("TUMAS_COMANDO", programma); });
        connect(&vista.comando, &ComandoTumas::fallito, &vista.comando,
                [programma] { qputenv("TUMAS_COMANDO", programma); });
        qputenv("TUMAS_COMANDO", QFile::encodeName(directory_.filePath("comando-assente")));
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 3);
        QCOMPARE(fallito.size(), 1);
        QCOMPARE(testo(pagina, "erroreStato"), fallito.first().at(0).toString());
        QCOMPARE(argomenti(), argomentiAttesi.mid(argomentiAttesi.indexOf("compat\nlist\n")));
        for (const auto &sezione : letture) {
            if (QString(sezione.comando) != "status") {
                QVERIFY(testo(pagina, sezione.errore).isEmpty());
                QVERIFY(!testo(pagina, sezione.campo).isEmpty());
            }
        }
    }

    void vmNonPronta()
    {
        QVERIFY(salva("vm", R"({
            "virtualizzazione":false,"kvm":false,"ram_byte":4294967296,"ram_livello":"insufficiente",
            "spazio_libero_byte":10737418240,
            "programmi":{"winboat":false,"podman":false,"podman_compose":false,"freerdp":false},
            "pronto":false,"mancanti":["virtualizzazione","kvm","ram","spazio","winboat","podman","podman_compose","freerdp"]
        })"));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(testo(pagina, "prontoVm"),
                 QString("Pronto per Windows in macchina virtuale: no. Manca: "
                         "virtualizzazione, KVM, RAM, spazio libero, WinBoat, Podman, podman-compose, FreeRDP"));
        QVERIFY(testo(pagina, "statoVirtualizzazione").contains("non attiva. Attiva VT-x o AMD-V nel BIOS o UEFI"));
        QCOMPARE(testo(pagina, "statoKvm"), QString("KVM: non disponibile"));
        QCOMPARE(testo(pagina, "statoRam"), QString("RAM: %1 GiB (insufficiente). Servono almeno 8 GiB.")
                     .arg(QLocale().toString(4.0, 'f', 1)));
        QCOMPARE(testo(pagina, "statoSpazio"), QString("Spazio libero: %1 GiB. Servono almeno 32 GiB nella cartella HOME.")
                     .arg(QLocale().toString(10.0, 'f', 1)));
        QCOMPARE(testo(pagina, "programmiVm"),
                 QString("WinBoat: assente\nPodman: assente\npodman-compose: assente\nFreeRDP: assente"));
    }

    void pulsantiInstallazione()
    {
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        QCOMPARE(testo(pagina, "installa-bottles"), QString("Installa Bottles"));
        QVERIFY(testo(pagina, "installa-steam").isEmpty());
        QCOMPARE(testo(pagina, "installa-heroic"), QString("Installa Heroic"));
        QVERIFY(salva("status", R"({"bottles":null,"steam":false})"));
        QVERIFY(premi(pagina, "aggiornaCompat"));
        QTRY_COMPARE(vista.finito.size(), 8);
        QVERIFY(testo(pagina, "installa-bottles").isEmpty());
        QCOMPARE(testo(pagina, "installa-steam"), QString("Installa Steam"));
        QVERIFY(testo(pagina, "installa-heroic").isEmpty());
        QVERIFY(salva("status.codice", "1"));
        QVERIFY(premi(pagina, "aggiornaCompat"));
        QTRY_COMPARE(vista.finito.size(), 12);
        QVERIFY(testo(pagina, "installa-steam").isEmpty());
    }

    void annullaInstallazione()
    {
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        auto *dialogo = pagina->findChild<QObject *>("confermaCompat");
        QVERIFY(dialogo);
        QQmlListReference azioni(dialogo, "customFooterActions");
        QCOMPARE(azioni.count(), 2);
        QVERIFY(QMetaObject::invokeMethod(azioni.at(0), "trigger"));
        QVERIFY(!vista.comando.occupato());
        QVERIFY(premi(pagina, "installa-bottles"));
        QTRY_VERIFY(dialogo->property("opened").toBool());
        QCOMPARE(azioni.at(1)->property("text").toString(), QString("Annulla"));
        QVERIFY(QMetaObject::invokeMethod(azioni.at(1), "trigger"));
        QTRY_VERIFY(!dialogo->property("visible").toBool());
        QVERIFY(!vista.comando.occupato());
        QCOMPARE(argomenti(), argomentiAttesi);
    }

    void installazione_data()
    {
        QTest::addColumn<QByteArray>("chiave");
        QTest::addColumn<QByteArray>("id");
        QTest::addColumn<QString>("nome");
        QTest::addColumn<int>("codice");
        QTest::addColumn<QByteArray>("errori");
        QTest::newRow("bottles") << QByteArray("bottles") << QByteArray("com.usebottles.bottles")
                                << QString("Bottles") << 0 << QByteArray();
        QTest::newRow("steam") << QByteArray("steam") << QByteArray("com.valvesoftware.Steam")
                              << QString("Steam") << 0 << QByteArray();
        QTest::newRow("heroic") << QByteArray("heroic") << QByteArray("com.heroicgameslauncher.hgl")
                               << QString("Heroic") << 0 << QByteArray();
        QTest::newRow("errore-stderr") << QByteArray("bottles") << QByteArray("com.usebottles.bottles")
                                      << QString("Bottles") << 7 << QByteArray("Installazione fallita.\n");
        QTest::newRow("errore-codice") << QByteArray("bottles") << QByteArray("com.usebottles.bottles")
                                      << QString("Bottles") << 8 << QByteArray();
    }

    void installazione()
    {
        QFETCH(QByteArray, chiave);
        QFETCH(QByteArray, id);
        QFETCH(QString, nome);
        QFETCH(int, codice);
        QFETCH(QByteArray, errori);
        QByteArray stato = statoValido;
        QVERIFY(salva("status", stato.replace("\"steam\":true", "\"steam\":false")));
        QVERIFY(salva("install.codice", QByteArray::number(codice)));
        QVERIFY(salva("install.stderr", errori));
        Vista vista;
        auto *pagina = vista.apri();
        QVERIFY(pagina);
        QTRY_COMPARE(vista.finito.size(), 4);
        auto *dialogo = pagina->findChild<QObject *>("confermaCompat");
        QVERIFY(dialogo);
        const QString pulsante = "installa-" + QString::fromLatin1(chiave);
        QVERIFY(premi(pagina, pulsante));
        QTRY_VERIFY(dialogo->property("opened").toBool());
        QCOMPARE(dialogo->property("title").toString(), QString("Installare %1?").arg(nome));
        QCOMPARE(dialogo->property("subtitle").toString(),
                 QString("L'applicazione viene installata da Flathub come applicazione di sistema. "
                         "L'eventuale password la chiede polkit."));
        QCOMPARE(argomenti(), argomentiAttesi);
        QVERIFY(!vista.comando.occupato());
        QQmlListReference azioni(dialogo, "customFooterActions");
        QCOMPARE(azioni.count(), 2);
        QCOMPARE(azioni.at(0)->property("text").toString(), QString("Installa"));
        QVERIFY(azioni.at(0)->property("enabled").toBool());
        QVERIFY(QMetaObject::invokeMethod(azioni.at(0), "trigger"));
        QVERIFY(QMetaObject::invokeMethod(azioni.at(0), "trigger"));
        const QByteArray attesi = argomentiAttesi + "install\n" + id + "\n--yes\n--fine--\n";
        QTRY_COMPARE(argomenti(), attesi);
        QVERIFY(vista.comando.operazioneInCorso());
        QCOMPARE(testo(pagina, "operazioneInCorso"), QString("Operazione in corso. Può durare diversi minuti."));
        for (const auto *nomeControllo : {"aggiornaCompat", "installa-bottles", "installa-steam", "installa-heroic"}) {
            auto *controllo = cercaControllo(pagina, nomeControllo);
            QVERIFY(controllo && controllo->isVisible() && !controllo->isEnabled());
        }
        QVERIFY(!azioni.at(0)->property("enabled").toBool());
        if (codice == 0) {
            const QByteArray campo = "\"" + chiave + "\":";
            QVERIFY(salva("status", stato.replace(campo + "false", campo + "true")));
        }
        QVERIFY(salva("sblocco"));
        QTRY_COMPARE(vista.finito.size(), codice == 0 ? 9 : 5);
        QCOMPARE(vista.finito.at(4).at(0).toInt(), codice);
        QTRY_VERIFY(!dialogo->property("visible").toBool());
        QVERIFY(QMetaObject::invokeMethod(azioni.at(0), "trigger"));
        QVERIFY(!vista.comando.occupato());
        QVERIFY(testo(pagina, "operazioneInCorso").isEmpty());
        if (codice == 0) {
            QCOMPARE(argomenti(), attesi + argomentiAttesi);
            QCOMPARE(testo(pagina, "esitoCompat"), QString("Installazione completata."));
            QVERIFY(testo(pagina, "erroreInstallazione").isEmpty());
            QVERIFY(testo(pagina, pulsante).isEmpty());
        } else {
            QCOMPARE(argomenti(), attesi);
            QVERIFY(testo(pagina, "esitoCompat").isEmpty());
            QCOMPARE(testo(pagina, "erroreInstallazione"), errori.isEmpty()
                ? QString("Operazione non riuscita (codice %1).").arg(codice) : QString::fromUtf8(errori.trimmed()));
            QVERIFY(!testo(pagina, pulsante).isEmpty());
        }
    }
};

QTEST_MAIN(TestCompat)
#include "tst_compat.moc"
