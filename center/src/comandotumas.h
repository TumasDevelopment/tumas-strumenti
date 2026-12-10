#pragma once

#include <QObject>
#include <QProcess>
#include <QStringList>
#include <QTimer>

class ComandoTumas : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool occupato READ occupato NOTIFY occupatoCambiato)
    Q_PROPERTY(int timeoutBreve READ timeoutBreve CONSTANT)
    Q_PROPERTY(int timeoutLungo READ timeoutLungo CONSTANT)

public:
    explicit ComandoTumas(QObject *genitore = nullptr);
    ~ComandoTumas() override;

    bool occupato() const { return occupato_; }
    int timeoutBreve() const { return 15000; }
    int timeoutLungo() const { return 120000; }

    Q_INVOKABLE void esegui(const QStringList &argomenti, int timeoutMs = 15000);

signals:
    void finito(int codiceUscita, const QString &uscitaStandard, const QString &erroriStandard);
    void fallito(const QString &messaggio);
    void occupatoCambiato();

private:
    void liberaComando();
    void segnalaFallimento(const QString &messaggio);

    QProcess processo_;
    QTimer timer_;
    bool occupato_ = false;
    bool tempoScaduto_ = false;
};
