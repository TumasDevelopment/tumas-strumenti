#pragma once

#include <QObject>
#include <QString>
#include <QStringList>
#include <QVariant>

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

class ElencoPalette : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QStringList nomi READ nomi NOTIFY cambiato)
    Q_PROPERTY(QString errore READ errore NOTIFY cambiato)

public:
    explicit ElencoPalette(QObject *genitore = nullptr) : QObject(genitore) {}

    QStringList nomi() const { return nomi_; }
    QString errore() const { return errore_; }

    Q_INVOKABLE bool leggi(const QString &testo);
    Q_INVOKABLE QString nomeLeggibile(const QString &nome) const;

signals:
    void cambiato();

private:
    bool rifiuta(const QString &messaggio);

    QStringList nomi_;
    QString errore_;
};

class ElencoApplicazioni : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantList applicazioni READ applicazioni NOTIFY cambiato)
    Q_PROPERTY(QString errore READ errore NOTIFY cambiato)

public:
    explicit ElencoApplicazioni(QObject *genitore = nullptr) : QObject(genitore) {}

    QVariantList applicazioni() const { return applicazioni_; }
    QString errore() const { return errore_; }

    Q_INVOKABLE bool leggi(const QString &testo);

signals:
    void cambiato();

private:
    bool rifiuta(const QString &messaggio);

    QVariantList applicazioni_;
    QString errore_;
};

class AppConsigliate : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantList elenco READ elenco NOTIFY cambiato)
    Q_PROPERTY(QString errore READ errore NOTIFY cambiato)

public:
    explicit AppConsigliate(QObject *genitore = nullptr) : QObject(genitore) {}

    QVariantList elenco() const { return elenco_; }
    QString errore() const { return errore_; }

    Q_INVOKABLE bool carica(const QString &percorso);

signals:
    void cambiato();

private:
    bool rifiuta(const QString &messaggio);

    QVariantList elenco_;
    QString errore_;
};

class CodaInstallazioni : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool inCorso READ inCorso NOTIFY cambiato)
    Q_PROPERTY(int indice READ indice NOTIFY cambiato)
    Q_PROPERTY(int totale READ totale NOTIFY cambiato)
    Q_PROPERTY(QString idCorrente READ idCorrente NOTIFY cambiato)
    Q_PROPERTY(QVariantList esiti READ esiti NOTIFY cambiato)
    Q_PROPERTY(bool completata READ completata NOTIFY cambiato)

public:
    explicit CodaInstallazioni(QObject *genitore = nullptr) : QObject(genitore) {}

    bool inCorso() const { return indice_ > 0; }
    int indice() const { return indice_; }
    int totale() const { return ids_.size(); }
    QString idCorrente() const { return inCorso() ? ids_.at(indice_ - 1) : QString(); }
    QVariantList esiti() const { return esiti_; }
    bool completata() const { return completata_; }

    Q_INVOKABLE void imposta(const QStringList &ids);
    Q_INVOKABLE QStringList argomentiCorrenti() const;
    Q_INVOKABLE void segnaEsito(int codiceUscita, const QString &erroriStandard);

signals:
    void cambiato();

private:
    QStringList ids_;
    int indice_ = 0;
    QVariantList esiti_;
    bool completata_ = false;
};
