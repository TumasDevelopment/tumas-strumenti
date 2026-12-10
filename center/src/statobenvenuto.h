#pragma once

#include <QObject>
#include <QString>

class StatoBenvenuto : public QObject
{
    Q_OBJECT

public:
    explicit StatoBenvenuto(QObject *genitore = nullptr);
    StatoBenvenuto(const QString &cartellaConfigurazione, QObject *genitore = nullptr);

    QString percorsoFile() const;
    Q_INVOKABLE bool proceduraFatta() const;
    Q_INVOKABLE bool deveEseguire(const QString &utente, bool sempre) const;
    Q_INVOKABLE bool segnaFatta();
    Q_INVOKABLE bool apriCenter();

private:
    QString cartellaConfigurazione_;
};
