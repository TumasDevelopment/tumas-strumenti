#pragma once

#include <QObject>
#include <QString>

class StatoSistema : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString immagine READ immagine NOTIFY cambiato)
    Q_PROPERTY(QString versione READ versione NOTIFY cambiato)
    Q_PROPERTY(QString digest READ digest NOTIFY cambiato)
    Q_PROPERTY(bool haAggiornamento READ haAggiornamento NOTIFY cambiato)
    Q_PROPERTY(QString versioneAggiornamento READ versioneAggiornamento NOTIFY cambiato)
    Q_PROPERTY(QString digestAggiornamento READ digestAggiornamento NOTIFY cambiato)
    Q_PROPERTY(bool rollback READ rollback NOTIFY cambiato)
    Q_PROPERTY(QString errore READ errore NOTIFY cambiato)

public:
    explicit StatoSistema(QObject *genitore = nullptr) : QObject(genitore) {}

    QString immagine() const { return immagine_; }
    QString versione() const { return versione_; }
    QString digest() const { return digest_; }
    bool haAggiornamento() const { return haAggiornamento_; }
    QString versioneAggiornamento() const { return versioneAggiornamento_; }
    QString digestAggiornamento() const { return digestAggiornamento_; }
    bool rollback() const { return rollback_; }
    QString errore() const { return errore_; }

    Q_INVOKABLE bool aggiorna(const QString &json);

signals:
    void cambiato();

private:
    bool rifiuta(const QString &dettaglio);

    QString immagine_;
    QString versione_;
    QString digest_;
    bool haAggiornamento_ = false;
    QString versioneAggiornamento_;
    QString digestAggiornamento_;
    bool rollback_ = false;
    QString errore_;
};
