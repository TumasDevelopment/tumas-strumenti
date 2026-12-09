# Prove manuali per `tumas`

Esegui le prove in una VM Tumas OS, evitando la macchina di costruzione. Usa
una sessione Plasma con un utente normale e il binario `tumas` nel `PATH`.
Durante tutte le prove verifica che non compaiano richieste di `sudo` o polkit.

## Versione del sistema

```sh
tumas versione
grep -E '^(PRETTY_NAME|IMAGE_VERSION|VERSION_ID)=' /etc/os-release
```

Confronta `Nome` con `PRETTY_NAME` e `Versione` con `IMAGE_VERSION`, usando
`VERSION_ID` solo se `IMAGE_VERSION` manca. Ignora le eventuali virgolette del file.

## Stato dell'immagine

```sh
rpm-ostree status
rpm-ostree status --json
tumas stato
tumas stato --json
```

Confronta l'immagine avviata, la versione, l'aggiornamento preparato e la
disponibilità del ritorno alla versione precedente con lo stato di
`rpm-ostree`. Confronta il digest breve con i primi 12 caratteri del `checksum`
dell'immagine avviata nel JSON di `rpm-ostree`.

Controlla con un parser JSON che il riepilogo sia valido. Se `jq` è disponibile,
puoi usare il comando seguente.

```sh
tumas stato --json | jq -e 'type == "object" and has("avviata") and has("aggiornamento") and has("rollback")'
```

Il controllo deve stampare `true`. I valori di `avviata`, `aggiornamento` e
`rollback` devono concordare con il riepilogo testuale. In assenza di un
aggiornamento preparato, `aggiornamento` deve essere `null`.

## Palette e varianti

```sh
tumas theme elenco
```

Verifica che compaiano `tumas-it`, `solarized`, `tumas-net` e `tumas-org`.

Esegui un comando per volta. Dopo ogni comando verifica il tema globale nelle
Impostazioni di sistema di Plasma, poi blocca la sessione e controlla che lo
sfondo corrisponda alla palette e alla variante applicate.

```sh
tumas theme set tumas-it chiaro
tumas theme set tumas-it scuro
tumas theme set solarized chiaro
tumas theme set solarized scuro
tumas theme set tumas-net chiaro
tumas theme set tumas-net scuro
tumas theme set tumas-org chiaro
tumas theme set tumas-org scuro
```

Ripeti gli stessi controlli con `auto` per ogni palette. `TUMAS_ORA` permette
di provare le ore di confine senza cambiare l'orologio della VM. Alle 07:00 il
tema e lo sfondo devono essere chiari. Alle 19:00 devono essere scuri.

```sh
TUMAS_ORA=07 tumas theme set tumas-it auto
TUMAS_ORA=19 tumas theme set tumas-it auto
TUMAS_ORA=07 tumas theme set solarized auto
TUMAS_ORA=19 tumas theme set solarized auto
TUMAS_ORA=07 tumas theme set tumas-net auto
TUMAS_ORA=19 tumas theme set tumas-net auto
TUMAS_ORA=07 tumas theme set tumas-org auto
TUMAS_ORA=19 tumas theme set tumas-org auto
```

## Errori attesi

Usa un percorso che sai essere assente nella VM. Esegui i tre comandi
separatamente e controlla il codice di uscita dopo ciascuno.

```sh
tumas theme set sconosciuta chiaro
echo "$?"
tumas theme set tumas-it sconosciuta
echo "$?"
TUMAS_RPM_OSTREE=/percorso/inesistente/rpm-ostree tumas stato
echo "$?"
```

Ogni comando deve terminare con un codice diverso da zero e indicare la causa
su standard error. Verifica che i messaggi segnalino rispettivamente una palette
sconosciuta, una variante sconosciuta e l'assenza di `rpm-ostree` al percorso
indicato. Dopo i due errori di `theme set`, verifica che tema e sfondo del blocco
schermo siano quelli applicati durante l'ultima prova riuscita.
