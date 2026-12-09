# Prove manuali per `tumas`

Esegui le prove in una VM Tumas OS, evitando la macchina di costruzione. Usa
una sessione Plasma con un utente normale e il binario `tumas` nel `PATH`.
Durante le prove di `versione`, `stato`, `theme elenco` e `theme set` non
devono comparire richieste di `sudo` o polkit. `update`, `rollback` e
`theme avvio` richiedono invece l'autorizzazione di amministratore tramite
polkit.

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

## Aggiornamento, ritorno indietro e tema di avvio (tumasd)

Usa una VM Tumas OS 0.3.2, dalla sessione Plasma attiva di un utente normale.
Parti con un aggiornamento disponibile ma ancora da preparare. Annota la
versione di partenza con `tumas versione` e controlla lo stato con `tumas stato`.

1. Avvia l'aggiornamento e annulla la richiesta di password di polkit.

   ```sh
   tumas update
   echo "$?"
   tumas stato
   ```

   Il codice di uscita deve essere diverso da zero e il messaggio deve
   indicare `Autorizzazione negata`. Lo stato non deve mostrare un
   aggiornamento pronto.

2. Ripeti il comando e inserisci la password di amministratore.

   ```sh
   tumas update
   tumas stato
   ```

   Il comando deve dire che l'aggiornamento sarà attivo dal prossimo riavvio.
   Lo stato deve mostrare l'aggiornamento pronto per il prossimo avvio.

3. Prima di impostare il tema di avvio, verifica che esista la cartella in cui
   `tumasd` scrive `50-tumas-palette.conf`. Se manca, riportalo nell'esito
   della prova.

   ```sh
   ls -ld /etc/plasmalogin.conf.d
   ```

   Imposta il tema di avvio Solarized scuro. Polkit deve chiedere di nuovo la
   password perché il tema di avvio usa un'altra azione. Inseriscila e verifica
   che il comando confermi il successo.

   ```sh
   tumas theme avvio solarized scuro
   ```

4. Entro pochi minuti, dalla stessa sessione attiva, imposta Tumas IT scuro.
   L'azione `net.tumas.tumasd.tema-avvio` è la stessa del passo precedente.
   Annota se polkit chiede di nuovo la password. Con `auth_admin_keep`, può
   chiederla di nuovo oppure accettare il comando senza chiederla, a seconda
   dell'agente polkit e della sessione.

   ```sh
   tumas theme avvio tumas-it scuro
   ```

5. Riavvia la VM. Controlla il tema di avvio Tumas IT scuro e lo sfondo
   corrispondente sulla schermata di accesso. Dopo l'accesso, verifica che
   sia in uso la nuova versione.

   ```sh
   tumas versione
   ```

6. Prepara il ritorno alla versione precedente. Polkit deve chiedere la
   password per questa azione. Inseriscila e, dopo la conferma del comando,
   riavvia la VM.

   ```sh
   tumas rollback
   ```

   Dopo il riavvio confronta il risultato con la versione di partenza.

   ```sh
   tumas versione
   ```

7. Esegui il comando provvisorio e verifica che abbia lo stesso effetto di
   `tumas theme avvio tumas-it scuro`. Dopo il riavvio controlla il tema di
   avvio e lo sfondo della schermata di accesso.

   ```sh
   sudo tumas-palette avvio tumas-it scuro
   ```

8. Quando non ci sono operazioni in corso, la chiamata seguente deve
   restituire `s ""`.

   ```sh
   busctl call net.tumas.Tumasd1 /net/tumas/Tumasd1 net.tumas.Tumasd1 OperazioneInCorso
   ```

9. Dopo la prima chiamata al servizio dall'avvio della VM, controlla che
   `tumasd` risulti attivo e che il suo registro non mostri errori imprevisti.

   ```sh
   systemctl status tumasd
   journalctl -u tumasd
   ```

### Verifica SELinux con `NoNewPrivileges`

Nella VM usa l'unità installata con `NoNewPrivileges=yes`. Esegui
l'aggiornamento tramite `tumasd` e cerca subito eventuali negazioni SELinux.

```sh
tumas update
sudo ausearch -m AVC,SELINUX_ERR -ts recent
```

Quando la VM è in uno stato che permette il ritorno alla versione precedente,
esegui anche il rollback tramite `tumasd` e ripeti il controllo.

```sh
tumas rollback
sudo ausearch -m AVC,SELINUX_ERR -ts recent
```

Entrambe le operazioni devono riuscire con `NoNewPrivileges` attivo. Annota
se compaiono negazioni `AVC` o `SELINUX_ERR` relative a `tumasd`, `bootc` o
`rpm-ostree` e riporta quelle che trovi.

### Prove delle opzioni di hardening

Prova queste direttive una per volta in un override temporaneo dell'unità
nella VM. Lascia `NoNewPrivileges=yes` attivo.

- `LockPersonality=yes`
- `RestrictRealtime=yes`
- `SystemCallArchitectures=native`
- `ProtectHostname=yes`
- `ProtectClock=yes`
- `UMask=0022`

Per ciascuna prova aggiungi solo la direttiva in esame nella sezione
`[Service]` dell'override. Ricarica systemd, riavvia `tumasd` e ripeti le tre
operazioni dalla sessione dell'utente normale. Esegui il rollback quando lo
stato della VM lo consente. Dopo ciascuna operazione controlla il registro
del servizio e cerca negazioni SELinux.

```sh
sudo systemctl daemon-reload
sudo systemctl restart tumasd
tumas update
sudo journalctl -u tumasd
sudo ausearch -m AVC,SELINUX_ERR -ts recent
tumas rollback
sudo journalctl -u tumasd
sudo ausearch -m AVC,SELINUX_ERR -ts recent
ls -ld /etc/plasmalogin.conf.d
tumas theme avvio tumas-it scuro
sudo journalctl -u tumasd
sudo ausearch -m AVC,SELINUX_ERR -ts recent
```

Se una prova fallisce, annota l'errore e rimuovi la direttiva dall'override.
Rimuovila anche dopo una prova riuscita, poi ricarica systemd e riavvia il
servizio prima di passare alla successiva. Attiva una direttiva in modo
permanente solo dopo una prova riuscita. Lascia invariato il file
`crates/tumasd/dati/tumasd.service` durante queste prove.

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

Prova anche gli argomenti non validi di `theme avvio`.

```sh
tumas theme avvio sconosciuta chiaro
echo "$?"
tumas theme avvio tumas-it auto
echo "$?"
```

Entrambi i comandi devono terminare con un codice diverso da zero. Verifica
che i messaggi su standard error contengano rispettivamente
`Palette sconosciuta: sconosciuta` e `Variante sconosciuta: auto`. Il comando
controlla questi argomenti prima di contattare `tumasd`, quindi polkit non deve
chiedere la password.
