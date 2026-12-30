#include "comandotumas.h"

#include <QFileInfo>
#include <QStandardPaths>

ComandoTumas::ComandoTumas(QObject *genitore)
    : QObject(genitore), processo_(this), timer_(this)
{
    timer_.setSingleShot(true);
    timer_.setTimerType(Qt::PreciseTimer);
    connect(&timer_, &QTimer::timeout, this, [this] {
        tempoScaduto_ = true;
        processo_.kill();
    });

    connect(&processo_, &QProcess::finished, this, [this](int codice, QProcess::ExitStatus stato) {
        const QString uscita = QString::fromUtf8(processo_.readAllStandardOutput());
        const QString errori = QString::fromUtf8(processo_.readAllStandardError());
        if (tempoScaduto_) {
            segnalaFallimento({});
            return;
        }
        liberaComando();
        emit finito(stato == QProcess::NormalExit ? codice : -1, uscita, errori);
    });

    connect(&processo_, &QProcess::errorOccurred, this, [this](QProcess::ProcessError errore) {
        if (errore != QProcess::FailedToStart) {
            return;
        }
        const QString percorso = processo_.program();
        const QFileInfo file(percorso);
        const bool eseguibile = percorso.contains(u'/')
            ? file.isFile() && file.isExecutable()
            : !QStandardPaths::findExecutable(percorso).isEmpty();
        if (!eseguibile) {
            segnalaFallimento(tr("Comando non trovato: %1.").arg(percorso));
        } else {
            segnalaFallimento(tr("Impossibile avviare il comando: %1.").arg(processo_.errorString()));
        }
    });
}

ComandoTumas::~ComandoTumas()
{
    timer_.stop();
    processo_.disconnect(this);
    if (processo_.state() != QProcess::NotRunning) {
        processo_.kill();
        processo_.waitForFinished(1000);
    }
}

void ComandoTumas::esegui(const QStringList &argomenti, int timeoutMs)
{
    if (occupato_) {
        return;
    }

#ifdef TUMAS_SOSTITUZIONE_PER_TEST
    QString percorso = qEnvironmentVariable("TUMAS_COMANDO");
    if (percorso.isEmpty()) {
        percorso = QStringLiteral("tumas");
    }
#else
    const QString percorso = QStringLiteral("tumas");
#endif
    processo_.setProgram(percorso);
    processo_.setArguments(argomenti);
    tempoScaduto_ = false;
    occupato_ = true;
    operazioneInCorso_ = timeoutMs >= timeoutOperazione();
    emit occupatoCambiato();
    timer_.start(timeoutMs);
    processo_.start();
}

void ComandoTumas::liberaComando()
{
    timer_.stop();
    occupato_ = false;
    operazioneInCorso_ = false;
    emit occupatoCambiato();
}

void ComandoTumas::segnalaFallimento(const QString &messaggio)
{
    const QString esito = tempoScaduto_
        ? tr("Tempo scaduto: il comando non ha finito in tempo.")
        : messaggio;
    liberaComando();
    emit fallito(esito);
}
