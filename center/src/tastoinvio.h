#pragma once

#include <QObject>

class TastoInvio : public QObject
{
public:
    using QObject::QObject;
    bool eventFilter(QObject *oggetto, QEvent *evento) override;
};
