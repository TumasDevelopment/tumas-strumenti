#include "modelli.h"

#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>

bool StatoSistema::aggiorna(const QString &json)
{
    QJsonParseError errore;
    const auto documento = QJsonDocument::fromJson(json.toUtf8(), &errore);
    if (errore.error != QJsonParseError::NoError) {
        return rifiuta(tr("JSON non valido."));
    }
    if (!documento.isObject()) {
        return rifiuta(tr("La radice deve essere un oggetto."));
    }

    const auto radice = documento.object();
    const auto avviata = radice.value("avviata");
    if (!avviata.isObject()) {
        return rifiuta(tr("Il campo avviata deve essere un oggetto."));
    }
    const auto immagine = avviata["immagine"];
    const auto versione = avviata["versione"];
    const auto digest = avviata["digest"];
    if (!immagine.isString() || !versione.isString() || !digest.isString()) {
        return rifiuta(tr("Immagine, versione e digest di avviata devono essere stringhe."));
    }

    const auto aggiornamento = radice.value("aggiornamento");
    const bool haAggiornamento = !aggiornamento.isNull() && !aggiornamento.isUndefined();
    if (haAggiornamento && !aggiornamento.isObject()) {
        return rifiuta(tr("Il campo aggiornamento deve essere nullo o un oggetto."));
    }
    const auto datiAggiornamento = aggiornamento.toObject();
    const auto versioneAggiornamento = datiAggiornamento.value("versione");
    const auto digestAggiornamento = datiAggiornamento.value("digest");
    if (haAggiornamento && (!versioneAggiornamento.isString() || !digestAggiornamento.isString())) {
        return rifiuta(tr("Versione e digest di aggiornamento devono essere stringhe."));
    }

    const auto rollback = radice.value("rollback");
    if (!rollback.isBool()) {
        return rifiuta(tr("Il campo rollback deve essere booleano."));
    }

    immagine_ = immagine.toString();
    versione_ = versione.toString();
    digest_ = digest.toString();
    haAggiornamento_ = haAggiornamento;
    versioneAggiornamento_ = versioneAggiornamento.toString();
    digestAggiornamento_ = digestAggiornamento.toString();
    rollback_ = rollback.toBool();
    errore_.clear();
    emit cambiato();
    return true;
}

bool StatoSistema::rifiuta(const QString &dettaglio)
{
    errore_ = tr("Risposta di tumas status non valida: %1").arg(dettaglio);
    emit cambiato();
    return false;
}

bool ElencoPalette::leggi(const QString &testo)
{
    QStringList nomi;
    const auto righe = testo.split(u'\n');
    for (qsizetype i = 0; i < righe.size(); ++i) {
        const auto riga = righe.at(i).trimmed();
        if (riga.isEmpty()) {
            continue;
        }
        const auto separatore = riga.indexOf(u':');
        if (separatore <= 0) {
            return rifiuta(tr("Elenco delle palette non valido alla riga %1.").arg(i + 1));
        }
        nomi.append(riga.left(separatore).trimmed());
    }

    if (nomi.isEmpty()) {
        return rifiuta(tr("Elenco delle palette non valido: nessuna palette."));
    }
    nomi_ = nomi;
    errore_.clear();
    emit cambiato();
    return true;
}

QString ElencoPalette::nomeLeggibile(const QString &nome) const
{
    if (nome == QStringLiteral("tumas-contrasto")) {
        return QStringLiteral("Tumas Alto Contrasto");
    }
    auto parole = nome.split(u'-', Qt::SkipEmptyParts);
    for (auto &parola : parole) {
        if (parola.compare(QStringLiteral("it"), Qt::CaseInsensitive) == 0) {
            parola = QStringLiteral("IT");
        } else {
            parola[0] = parola.at(0).toUpper();
        }
    }
    return parole.join(u' ');
}

bool ElencoPalette::rifiuta(const QString &messaggio)
{
    errore_ = messaggio;
    emit cambiato();
    return false;
}

bool ElencoApplicazioni::leggi(const QString &testo)
{
    QVariantList applicazioni;
    bool intestazioneLetta = false;
    const auto righe = testo.split(u'\n');
    for (qsizetype i = 0; i < righe.size(); ++i) {
        auto riga = righe.at(i);
        if (riga.endsWith(u'\r')) {
            riga.chop(1);
        }
        if (riga.trimmed().isEmpty() && !riga.contains(u'\t')) {
            continue;
        }
        if (!intestazioneLetta) {
            if (riga != QStringLiteral("ID\tNome\tVersione\tOrigine")) {
                break;
            }
            intestazioneLetta = true;
            continue;
        }

        const auto campi = riga.split(u'\t');
        if (campi.size() != 4) {
            return rifiuta(tr("output di tumas list non valido alla riga %1: attesi 4 campi, trovati %2.")
                           .arg(i + 1).arg(campi.size()));
        }
        applicazioni.append(QVariantMap{
            {"id", campi.at(0)},
            {"nome", campi.at(1)},
            {"versione", campi.at(2).isEmpty() ? tr("sconosciuta") : campi.at(2)},
            {"origine", campi.at(3)}
        });
    }

    if (!intestazioneLetta) {
        return rifiuta(tr("output di tumas list non valido: manca l'intestazione."));
    }
    applicazioni_ = applicazioni;
    errore_.clear();
    emit cambiato();
    return true;
}

bool ElencoApplicazioni::rifiuta(const QString &messaggio)
{
    errore_ = messaggio;
    emit cambiato();
    return false;
}

bool AppConsigliate::carica(const QString &percorso)
{
    QFile file(percorso);
    if (!file.open(QIODevice::ReadOnly)) {
        return rifiuta(tr("File delle applicazioni consigliate non trovato."));
    }

    QJsonParseError errore;
    const auto radice = QJsonValue::fromJson(file.readAll(), &errore);
    if (errore.error != QJsonParseError::NoError) {
        return rifiuta(tr("JSON non valido."));
    }
    if (!radice.isArray()) {
        return rifiuta(tr("La radice deve essere un elenco."));
    }

    QVariantList elenco;
    const auto applicazioni = radice.toArray();
    for (qsizetype i = 0; i < applicazioni.size(); ++i) {
        const auto applicazione = applicazioni.at(i).toObject();
        const auto id = applicazione.value("id");
        const auto nome = applicazione.value("nome");
        const auto descrizione = applicazione.value("descrizione");
        if (!id.isString() || id.toString().isEmpty() || !nome.isString() || !descrizione.isString()) {
            return rifiuta(tr("Applicazione senza id/nome/descrizione alla riga %1.").arg(i + 1));
        }
        elenco.append(QVariantMap{
            {"id", id.toString()}, {"nome", nome.toString()}, {"descrizione", descrizione.toString()}
        });
    }
    elenco_ = elenco;
    errore_.clear();
    emit cambiato();
    return true;
}

bool AppConsigliate::rifiuta(const QString &messaggio)
{
    errore_ = messaggio;
    emit cambiato();
    return false;
}

void CodaInstallazioni::imposta(const QStringList &ids)
{
    ids_ = ids;
    ids_.removeAll(QString());
    esiti_.clear();
    completata_ = ids_.isEmpty();
    indice_ = completata_ ? 0 : 1;
    emit cambiato();
}

QStringList CodaInstallazioni::argomentiCorrenti() const
{
    return inCorso() ? QStringList{"install", idCorrente(), "--yes"} : QStringList{};
}

void CodaInstallazioni::segnaEsito(int codiceUscita, const QString &erroriStandard)
{
    if (!inCorso()) {
        return;
    }
    const bool riuscita = codiceUscita == 0;
    QString messaggio = riuscita ? QString() : erroriStandard.trimmed();
    if (!riuscita && messaggio.isEmpty()) {
        messaggio = tr("Codice %1.").arg(codiceUscita);
    }
    esiti_.append(QVariantMap{{"id", idCorrente()}, {"riuscita", riuscita}, {"messaggio", messaggio}});
    completata_ = indice_ == totale();
    indice_ = completata_ ? 0 : indice_ + 1;
    emit cambiato();
}
