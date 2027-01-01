# Prove manuali per `tumas`

Esegui le prove in una VM Tumas OS, evitando la macchina di costruzione. Usa
una sessione Plasma con un utente normale e il binario `tumas` nel `PATH`.
Durante le prove di `version`, `status`, `theme list` e `theme set` non
devono comparire richieste di `sudo` o polkit. `update`, `rollback` e
`theme boot` richiedono invece l'autorizzazione di amministratore tramite
polkit. `install` e `remove` usano la regola polkit di Flatpak e chiamano
Flatpak direttamente, senza passare da `tumasd` o usare `sudo` o `pkexec`.
Gli utenti del gruppo `wheel` in una sessione locale e attiva operano senza
password. Agli altri è richiesta la password di amministratore.

I messaggi attesi nelle altre sezioni sono riportati in italiano. Esegui
quelle prove da una shell con `export TUMAS_LINGUA=it` e avvia dalla stessa
shell le app grafiche quando vuoi verificare i messaggi del comando che
mostrano.

## Lingua

1. Senza impostazioni di lingua, controlla l'aiuto generale e quello di
   `theme`, usato qui come esempio di sottocomando. Devono comparire
   `Usage:`, `Commands:` e `Options:`. Ripeti in italiano e verifica
   `Uso:`, `Comandi:` e `Opzioni:`. In entrambi i casi controlla che i nomi
   dei comandi e delle opzioni rimangano in inglese. Controlla anche
   `tumas migrate copy --help` nelle due lingue per i valori di `--folders`
   e le opzioni `--from`, `--onedrive`, `--dry-run` e `--json`.

   ```sh
   env -u TUMAS_LINGUA -u LC_ALL -u LC_MESSAGES -u LANG tumas --help
   env -u TUMAS_LINGUA -u LC_ALL -u LC_MESSAGES -u LANG tumas theme --help
   TUMAS_LINGUA=it tumas --help
   TUMAS_LINGUA=it tumas theme --help
   ```

2. Controlla le etichette dei riepiloghi e i messaggi di questi comandi in
   inglese. Ripeti ciascuna riga con `TUMAS_LINGUA=it` e verifica l'italiano.
   Confronta per esempio `Booted image` con `Immagine avviata` e
   `light and dark` con `chiara e scura`. Verifica anche che le dimensioni
   leggibili mantengano la virgola decimale.

   ```sh
   TUMAS_LINGUA=en tumas status
   TUMAS_LINGUA=en tumas theme list
   TUMAS_LINGUA=en tumas compat status
   TUMAS_LINGUA=en tumas hardware
   ```

   Con `tumas compat list`, verifica che le etichette e i valori enumerati
   seguano la lingua scelta e che nomi e note rimangano quelli del file
   `programmi.toml`.

3. Esegui questi comandi e verifica che la prima e la quinta riga mostrino
   l'aiuto in inglese e che la seconda, la terza e la quarta lo mostrino in
   italiano.

   ```sh
   env -u TUMAS_LINGUA -u LC_MESSAGES -u LANG LC_ALL=en_US.UTF-8 tumas --help
   env -u TUMAS_LINGUA -u LC_ALL -u LC_MESSAGES LANG=it_IT.UTF-8 tumas --help
   env -u TUMAS_LINGUA -u LC_ALL LC_MESSAGES=it_IT.UTF-8 LANG=en_US.UTF-8 tumas --help
   env -u TUMAS_LINGUA LC_ALL=C.UTF-8 LC_MESSAGES=it_IT.UTF-8 LANG=en_US.UTF-8 tumas --help
   TUMAS_LINGUA=en LC_ALL=it_IT.UTF-8 tumas --help
   ```

   Ripeti la prova senza variabili del punto 1. Poi imposta solo `LANG`
   prima a `C.UTF-8` e poi a `fr_FR.UTF-8`. In tutti e tre i casi l'aiuto
   deve essere in inglese.

4. Con gli stessi dati di partenza e `jq` disponibile, confronta lo standard output in
   italiano e in inglese. I due risultati devono coincidere per `tumas list`
   e per i comandi che producono JSON, tranne il contenuto di `avvisi` in
   `tumas hardware --json`.

   ```sh
   (
     set -e
     cartella=$(mktemp -d)
     trap 'rm -rf -- "$cartella"' EXIT

     confronta() {
       italiano=$(TUMAS_LINGUA=it tumas "$@")
       inglese=$(TUMAS_LINGUA=en tumas "$@")
       printf '%s\n' "$italiano" > "$cartella/it"
       printf '%s\n' "$inglese" > "$cartella/en"
       diff -u "$cartella/it" "$cartella/en"
     }

     confronta list
     confronta status --json
     confronta compat status --json
     confronta compat list --json
     confronta compat dualboot --json
     confronta compat vm --json
     confronta migrate find --json

     for lingua in it en; do
       TUMAS_LINGUA=$lingua tumas hardware --json > "$cartella/hardware-$lingua.json"
       jq -S 'del(.avvisi)' "$cartella/hardware-$lingua.json" > "$cartella/$lingua"
       jq -r '.avvisi[]' "$cartella/hardware-$lingua.json"
     done
     diff -u "$cartella/it" "$cartella/en"
   )
   ```

   In presenza di un avviso hardware, confronta il testo italiano e quello
   inglese stampati da `jq`. Per `list` controlla
   anche l'intestazione `ID\tNome\tVersione\tOrigine` con tabulazioni e,
   se un'app è priva di versione, il segnaposto `sconosciuta`. Con il
   profilo di prova della sezione [Migrazione da Windows](#migrazione-da-windows)
   ripeti il confronto per `tumas migrate copy --from "$profilo" --dry-run --json`.

5. Avvia `tumas-center` e `tumas-benvenuto --sempre` con `TUMAS_LINGUA=en`
   nella VM. Ripeti le prove di Sistema, Aspetto, tema di avvio e
   installazione e rimozione delle app descritte nelle sezioni dedicate.
   Verifica che le interfacce restino in italiano e che funzionino le
   operazioni basate su `status`, `theme list`, `theme set`, `theme boot`
   e `--yes`. Verifica che gli esiti restituiti da `tumasd` per il tema di
   avvio restino in italiano.

## Versione del sistema

```sh
tumas version
tumas --version
tumas -V
grep -E '^(PRETTY_NAME|IMAGE_VERSION|VERSION_ID)=' /etc/os-release
```

Confronta `Nome` con `PRETTY_NAME` e `Versione` con `IMAGE_VERSION`, usando
`VERSION_ID` solo se `IMAGE_VERSION` manca. Ignora le eventuali virgolette del file.

Per `tumas --version` e `tumas -V`, verifica che ciascun comando stampi solo
la riga `tumas <versione>` con la versione del pacchetto Cargo, esca con
codice 0 e lasci vuoto lo standard error.

## Stato dell'immagine

```sh
rpm-ostree status
rpm-ostree status --json
tumas status
tumas status --json
```

Confronta l'immagine avviata, la versione, l'aggiornamento preparato e la
disponibilità del ritorno alla versione precedente con lo stato di
`rpm-ostree`. Nel JSON di `rpm-ostree` confronta il digest breve con i
primi 12 caratteri di `container-image-reference-digest` dopo `sha256:`,
oppure con i primi 12 caratteri del `checksum` se il digest manca.

Controlla con un parser JSON che il riepilogo sia valido. Se `jq` è disponibile,
puoi usare il comando seguente.

```sh
tumas status --json | jq -e 'type == "object" and has("avviata") and has("aggiornamento") and has("rollback")'
```

Il controllo deve stampare `true`. I valori di `avviata`, `aggiornamento` e
`rollback` devono concordare con il riepilogo testuale. In assenza di un
aggiornamento preparato, `aggiornamento` deve essere `null`.

## Palette e varianti

```sh
tumas theme list
```

Verifica che compaiano `tumas-it`, `solarized`, `tumas-net` e `tumas-org`.

Esegui un comando per volta. Dopo ogni comando verifica il tema globale nelle
Impostazioni di sistema di Plasma, poi blocca la sessione e controlla che lo
sfondo corrisponda alla palette e alla variante applicate.

```sh
tumas theme set tumas-it light
tumas theme set tumas-it dark
tumas theme set solarized light
tumas theme set solarized dark
tumas theme set tumas-net light
tumas theme set tumas-net dark
tumas theme set tumas-org light
tumas theme set tumas-org dark
```

Nella VM, ripeti questa prova per ogni palette, inclusa `tumas-contrasto`.
Imposta `auto` e verifica che `kreadconfig6` risponda `true`.

```sh
tumas theme set PALETTE auto
kreadconfig6 --file kdeglobals --group KDE --key AutomaticLookAndFeel
sudo timedatectl set-ntp false
sudo timedatectl set-time 12:00:00
```

Attendi qualche secondo e controlla che il tema e lo sfondo del blocco schermo
siano chiari. Resta nella stessa sessione e sposta l'orologio alle 23:00.

```sh
sudo timedatectl set-time 23:00:00
```

Attendi qualche secondo e controlla che entrambi siano scuri, sempre nella
stessa sessione. Alla fine della prova riattiva l'ora automatica.

```sh
sudo timedatectl set-ntp true
```

## Aggiornamento, ritorno indietro e tema di avvio (tumasd)

Usa una VM Tumas OS 0.3.2, dalla sessione Plasma attiva di un utente normale.
Parti con un aggiornamento disponibile ma ancora da preparare. Annota la
versione di partenza con `tumas version` e controlla lo stato con `tumas status`.

1. Avvia l'aggiornamento e annulla la richiesta di password di polkit.

   ```sh
   tumas update
   echo "$?"
   tumas status
   ```

   Il codice di uscita deve essere diverso da zero e il messaggio deve
   indicare `Autorizzazione negata`. Lo stato non deve mostrare un
   aggiornamento pronto.

2. Ripeti il comando e inserisci la password di amministratore.

   ```sh
   tumas update
   tumas status
   ```

   Il comando deve dire che l'aggiornamento sarà attivo dal prossimo riavvio.
   Lo stato deve mostrare l'aggiornamento pronto per il prossimo avvio.

3. Imposta il tema di avvio Solarized scuro. Polkit deve chiedere di nuovo la
   password perché il tema di avvio usa un'altra azione. Inseriscila e verifica
   che il comando confermi il successo.

   ```sh
   tumas theme boot solarized dark
   ```

4. Entro pochi minuti, dalla stessa sessione attiva, imposta Tumas IT scuro.
   L'azione `net.tumas.tumasd.tema-avvio` è la stessa del passo precedente.
   Annota se polkit chiede di nuovo la password. Con `auth_admin_keep`, può
   chiederla di nuovo oppure accettare il comando senza chiederla, a seconda
   dell'agente polkit e della sessione.

   ```sh
   tumas theme boot tumas-it dark
   ```

5. Riavvia la VM. Controlla il tema di avvio Tumas IT scuro e lo sfondo
   corrispondente sulla schermata di accesso. Dopo l'accesso, verifica che
   sia in uso la nuova versione.

   ```sh
   tumas version
   ```

6. Prepara il ritorno alla versione precedente. Polkit deve chiedere la
   password per questa azione. Inseriscila e, dopo la conferma del comando,
   riavvia la VM.

   ```sh
   tumas rollback
   ```

   Dopo il riavvio confronta il risultato con la versione di partenza.

   ```sh
   tumas version
   ```

7. Esegui `tumas-palette` e verifica che abbia lo stesso effetto di
   `tumas theme boot tumas-it dark`. Dopo il riavvio controlla il tema di
   avvio e lo sfondo della schermata di accesso.

   ```sh
   sudo tumas-palette boot tumas-it dark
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

### Aggiornamento con pacchetti aggiunti

1. In una VM Tumas OS con un aggiornamento disponibile, annota l'immagine in
   uso con `tumas status`. Scegli un pacchetto Fedora assente dalla VM,
   aggiungilo con `sudo rpm-ostree install NOME_PACCHETTO` e riavvia.
2. Esegui `tumas update` e controlla che in `journalctl -u tumasd` compaia
   `Pacchetti aggiunti con rpm-ostree: uso rpm-ostree upgrade.`
3. Riavvia e verifica con `rpm -q NOME_PACCHETTO` che il pacchetto sia ancora
   installato e con `tumas status` che sia in uso la nuova immagine.
4. Ripeti dalla stessa condizione iniziale della VM, eseguendo `tumas update`
   subito dopo l'installazione del pacchetto. Controlla la stessa riga nel
   registro, poi riavvia e verifica di nuovo il pacchetto e l'immagine.

### Ritorno indietro con pacchetti aggiunti

Parti dalla VM dopo il primo aggiornamento e riavvio della prova precedente.
Con `rpm-ostree status` annota l'immagine precedente e il pacchetto che
aveva. Controlla con `bootc status --json` che `status.rollback.incompatible`
sia `true` e `status.staged` sia `null`. Salva uno snapshot della VM e
ripristinalo prima di ogni caso.

1. Senza modifiche in attesa, esegui `tumas rollback`. Deve riuscire e il
   registro di `tumasd` deve indicare l'uso di `rpm-ostree rollback`. Riavvia
   e verifica con `tumas status` e `rpm -q NOME_PACCHETTO` che siano in uso
   l'immagine precedente e il suo pacchetto aggiunto.
2. Scegli un secondo pacchetto assente dalla VM e aggiungilo con
   `sudo rpm-ostree install ALTRO_PACCHETTO`. Esegui `tumas rollback` prima
   di riavviare. Deve riuscire e il registro deve indicare che scarta le
   modifiche in attesa. Riavvia e verifica l'immagine precedente con `tumas status`.
   Con `rpm -q` verifica che il primo pacchetto sia installato e il secondo sia assente.
3. Esegui `tumas rollback` e, senza riavviare, `tumas theme boot solarized dark`.
   Controlla con `bootc status --json` che `status.rollbackQueued` sia `true`
   e `status.staged` sia un oggetto. Esegui di nuovo `tumas rollback`. Deve
   fallire e il registro deve indicare di riavviare prima di riprovare.
   `rpm-ostree status` deve mostrare ancora la versione precedente.

### Ritorno dopo la scelta dal menu di avvio

1. In una VM Tumas OS con due versioni senza pacchetti aggiunti, riavvia e
   scegli la seconda voce nel menu di avvio.
2. Annota la versione in uso con `tumas status` e controlla con
   `bootc status --json` che `status.rollbackQueued` sia `true`.
3. Esegui `tumas rollback` e controlla che `journalctl -u tumasd` indichi
   l'uso di `rpm-ostree rollback`.
4. Riavvia senza toccare il menu e controlla con `tumas status` che sia
   ancora in uso la versione scelta.
5. Ripeti la prova con pacchetti aggiunti solo nella versione che scegli dal
   menu, poi con pacchetti aggiunti solo nell'altra versione.

### Aggiornamento dopo la scelta del tema di avvio

1. In una VM Tumas OS senza pacchetti aggiunti e con un aggiornamento
   disponibile, annota l'immagine in uso con `tumas status` ed esegui
   `tumas theme boot solarized dark`.
2. Senza riavviare, esegui `tumas update` e controlla che in
   `journalctl -u tumasd` compaia
   `Modifiche in attesa del riavvio: uso rpm-ostree upgrade.`
3. Riavvia e verifica che `/proc/cmdline` contenga `plymouth.splash=solarized`
   e che `tumas status` mostri la nuova immagine.

### Aggiornamento senza novità

1. In una VM Tumas OS già aggiornata e senza modifiche in attesa di riavvio,
   esegui `tumas update` e verifica che risponda «Il sistema è già aggiornato.»
2. Nella stessa VM, scegli un altro tema di avvio con
   `tumas theme boot solarized dark`. Senza riavviare, esegui di nuovo
   `tumas update` e verifica che risponda «Nessun aggiornamento nuovo. Le
   modifiche già preparate saranno attive dal prossimo riavvio.»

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

L'unità installata contiene queste sei direttive.

- `LockPersonality=yes`
- `RestrictRealtime=yes`
- `SystemCallArchitectures=native`
- `ProtectHostname=yes`
- `ProtectClock=yes`
- `UMask=0022`

Nella VM usa l'unità installata senza override. Controlla che le sei
direttive siano attive.

```sh
systemctl show tumasd.service -p LockPersonality -p RestrictRealtime \
  -p SystemCallArchitectures -p ProtectHostname -p ProtectClock -p UMask
```

Dalla sessione dell'utente normale esegui le operazioni in quest'ordine.
Riavvia tra un'operazione e l'altra quando serve.

1. Installa un aggiornamento disponibile con `tumas update`.
2. Cambia il tema di avvio con `tumas theme boot tumas-it dark`.
3. Aggiungi un gruppo di librerie assente, per esempio con
   `tumas libs install compat`.
4. Torna alla versione precedente con `tumas rollback`.

Dopo ciascuna operazione controlla il registro del servizio e cerca
negazioni SELinux.

```sh
sudo journalctl -u tumasd
sudo ausearch -m AVC,SELINUX_ERR -ts recent
```

Se un'operazione fallisce, annota l'errore. Per trovare la causa, disattiva
una direttiva per volta in un override temporaneo in
`/run/systemd/system/tumasd.service.d/`. Ricarica systemd con
`sudo systemctl daemon-reload`, riavvia il servizio con
`sudo systemctl restart tumasd` e ripeti l'operazione. A fine prova rimuovi
l'override, ricarica systemd e riavvia il servizio. Modifica l'unità nel
repository solo dopo aver individuato la direttiva responsabile.

## Errori attesi

Usa un percorso che sai essere assente nella VM. Esegui i tre comandi
separatamente e controlla il codice di uscita dopo ciascuno.

```sh
tumas theme set sconosciuta light
echo "$?"
tumas theme set tumas-it sconosciuta
echo "$?"
TUMAS_RPM_OSTREE=/percorso/inesistente/rpm-ostree tumas status
echo "$?"
```

Ogni comando deve terminare con un codice diverso da zero e indicare la causa
su standard error. Verifica che i messaggi segnalino rispettivamente una palette
sconosciuta, una variante sconosciuta e l'assenza di `rpm-ostree` al percorso
indicato. Dopo i due errori di `theme set`, verifica che tema e sfondo del blocco
schermo siano quelli applicati durante l'ultima prova riuscita.

Prova anche gli argomenti non validi di `theme boot`.

```sh
tumas theme boot sconosciuta light
echo "$?"
tumas theme boot tumas-it auto
echo "$?"
```

Entrambi i comandi devono terminare con un codice diverso da zero. Verifica
che i messaggi su standard error contengano rispettivamente
`Palette sconosciuta: sconosciuta` e `Variante sconosciuta: auto`. Il comando
controlla questi argomenti prima di contattare `tumasd`, quindi polkit non deve
chiedere la password.

## Applicazioni Flatpak

```sh
tumas install ID
tumas install --yes ID
tumas remove ID
tumas remove --yes ID
tumas list
tumas search TEXT
```

Usa una VM Tumas OS 0.3.3 con Flatpak 1.18 e il remoto di sistema `flathub`.
Parti senza Calcolatrice di GNOME (`org.gnome.Calculator`) installata.
Per le prove sui permessi usa una sessione locale e attiva.

1. **Utente del gruppo `wheel`.** Esegui i comandi nell'ordine indicato.
   Conferma l'installazione e la rimozione quando lo chiede Flatpak. In
   entrambi i casi non deve essere richiesta la password. Verifica che il
   primo `tumas list` mostri `org.gnome.Calculator` e che il secondo non lo
   mostri più.

   ```sh
   tumas install org.gnome.Calculator
   tumas list
   tumas remove org.gnome.Calculator
   tumas list
   ```

2. **Opzione `--yes`.** Ripeti installazione e rimozione nella stessa sessione.
   Flatpak non deve chiedere conferma. Annota se compare una richiesta di
   password e controlla l'elenco dopo ogni operazione.

   ```sh
   tumas install --yes org.gnome.Calculator
   tumas list
   tumas remove --yes org.gnome.Calculator
   tumas list
   ```

3. **Utente non wheel.** Avvia l'installazione e confermala. Alla richiesta
   della password di amministratore, annulla. Verifica che il codice di uscita
   sia diverso da zero, che compaia `Installazione non riuscita` e che
   l'applicazione non risulti nell'elenco.

   ```sh
   tumas install org.gnome.Calculator
   echo "$?"
   tumas list
   ```

   Ripeti l'installazione inserendo la password di amministratore e verifica
   che l'applicazione compaia. Poi conferma la rimozione e annota se la
   password viene chiesta di nuovo. Può dipendere dall'agente polkit e dalla
   sessione. Controlla che l'applicazione sia stata rimossa.

   ```sh
   tumas install org.gnome.Calculator
   tumas list
   tumas remove org.gnome.Calculator
   tumas list
   ```

4. **Identificativo non valido e testo di ricerca non valido.** Esegui i
   comandi seguenti uno alla volta. Le installazioni devono segnalare
   `Identificativo Flatpak non valido`. Le ricerche devono segnalare
   `Testo di ricerca non valido` e indicare il motivo. Tutti e cinque i
   comandi devono fallire prima di chiamare Flatpak, senza richieste di
   password. Verifica con `tumas list` che l'elenco sia invariato.

   ```sh
   tumas install org.esempio
   tumas install -org.esempio.App
   tumas search ''
   tumas search "$(printf '%0101d' 0)"
   tumas search -calcolatrice
   ```

5. **Rete assente.** Disconnetti la rete della VM. Per provare l'errore di
   installazione, parti da uno stato in cui Flatpak debba ancora scaricare
   l'applicazione. Conferma se richiesto. Verifica che il codice di uscita
   sia diverso da zero e che compaia `Installazione non riuscita`.
   Annota anche il codice di uscita della ricerca. Flatpak può usare il
   catalogo locale e può terminare con successo anche se non riesce ad
   aggiornarlo. Se Flatpak fallisce, `tumas search` deve uscire con un codice
   diverso da zero e mostrare `Ricerca non riuscita`. `tumas list` deve
   continuare a funzionare. Ricollega la rete al termine.

   ```sh
   tumas install org.gnome.Calculator
   echo "$?"
   tumas search calcolatrice
   echo "$?"
   tumas list
   ```

6. **Confronto con Flatpak.** Confronta gli elenchi e poi i risultati delle
   due ricerche. `tumas list` deve riportare le stesse applicazioni nelle
   colonne `ID`, `Nome`, `Versione` e `Origine`, con `sconosciuta` al posto
   delle versioni mancanti. `tumas search` deve stampare i risultati di
   `flatpak search`.

   ```sh
   tumas list
   flatpak list --app --columns=application,name,version,origin
   tumas search calcolatrice
   flatpak search calcolatrice
   ```

## Programmi Windows

Esegui le prove in una VM Tumas OS con Wine 11 di Fedora e senza Bottles
installato. Usa un eseguibile e un pacchetto di prova, qui chiamati
`programma.exe` e `pacchetto.msi`.

1. Esegui `tumas compat status` e `tumas compat status --json`. Verifica la
   versione di Wine, `Bottles: non installato` e lo stato di Steam e Heroic.
   Nel JSON controlla che `bottles` valga `false` e che gli altri campi
   corrispondano al riepilogo testuale.

   Verifica questi quattro controlli. Per NTSYNC e GameMode, se il rispettivo
   `test` riesce, la riga deve riportare lo stato positivo e la chiave JSON deve
   valere `true`; se fallisce, verifica lo stato negativo e il valore `false`.
   Per DXVK e VKD3D-Proton sono attivi quando `readlink` restituisce
   esattamente la DLL attesa e quella DLL esiste: per DXVK
   `/usr/lib64/wine-wow64/wine/x86_64-windows/dxvk-d3d11.dll`, per
   VKD3D-Proton
   `/usr/lib64/wine-wow64/wine/x86_64-windows/vkd3d-proton-d3d12.dll`.

   | Controllo | Riga di `status` | Chiave JSON |
   | --- | --- | --- |
   | `test -e /dev/ntsync` | `NTSYNC: attivo` / `NTSYNC: non attivo` | `ntsync` |
   | `readlink '/etc/alternatives/wine-d3d11(x86-64)'` | `DXVK: attivo` / `DXVK: non attivo` | `dxvk` |
   | `readlink '/etc/alternatives/wine-d3d12(x86-64)'` | `VKD3D-Proton: attivo` / `VKD3D-Proton: non attivo` | `vkd3d_proton` |
   | `test -e /usr/bin/gamemoded` | `GameMode: attivo` / `GameMode: non attivo` | `gamemode` |

   Confronta anche `test -x /usr/bin/gamemoded` con il riepilogo: verifica il
   permesso di esecuzione. Se gli esiti differiscono, usa i controlli della
   tabella come riferimento.
2. Esegui `tumas compat run programma.exe` e `tumas compat run pacchetto.msi`.
   Verifica che il programma parta con Wine e che l'installatore si apra con
   `msiexec`. Entrambi i comandi mostrano il suggerimento per installare Bottles.
3. Esegui `tumas install com.usebottles.bottles`. Controlla che
   `tumas compat status` mostri `Bottles: installato`. Esegui
   `tumas compat run programma.exe`. Al primo avvio Bottles mostra la propria
   guida e il programma richiesto può non partire. Completa la guida e ripeti
   i due comandi `tumas compat run` del punto 2. Verifica che aprano i file con
   Bottles senza avviare Wine di sistema.
4. Fai doppio clic su entrambi i file nel gestore file. Con Bottles installato
   deve aprirsi Bottles. Esegui `tumas remove com.usebottles.bottles` e riprova:
   i file devono aprirsi con Wine. Annota se l'associazione è ancora assente
   nell'immagine.
5. Esegui `tumas compat run documento.txt` e `tumas compat run mancante.exe`.
   Verifica che escano con un codice diverso da zero e che mostrino,
   rispettivamente, `Estensione non valida` e `File non trovato`.
6. Esegui `tumas compat list`, `tumas compat list office` e
   `tumas compat list --json`. L'elenco iniziale deve contenere solo Adobe
   Creative Cloud, Microsoft Office recente, giochi con anti-cheat a livello
   di kernel, driver per Windows, alcuni sistemi anticopia e Notepad++.
   Il filtro `office` deve mostrare solo Microsoft Office recente. Verifica
   nome, stato, via, nota se presente e il collegamento alla ricerca del nome
   su ProtonDB per ogni voce. Nel JSON verifica che l'array abbia sei oggetti con i
   campi `nome`, `stato`, `via`, `nota` e `protondb`. Controlla che `nota`
   valga `null` per le voci senza nota. Disconnetti la rete della VM, ripeti
   i tre comandi e verifica che diano gli stessi risultati. Poi riconnetti
   la rete.
7. Verifica che `/usr/share/tumas/compat/programmi.toml` sia leggibile e
   contenga le sei voci. Per proporne una nuova, aggiungi un blocco
   `[[programmi]]` a `crates/tumas/dati/compat/programmi.toml` nel repository
   con `nome`, `stato`, `via` e una `nota` facoltativa. Apri una pull request.
8. Prova facoltativa nella VM. Sposta temporaneamente il file con `sudo`
   e verifica che `tumas compat list` fallisca con `File dei programmi non
   trovato`. Il blocco ripristina il file all'uscita, anche se la prova
   fallisce. Infine verifica che la lista sia di nuovo disponibile.

   ```sh
   (
     set -e
     file=/usr/share/tumas/compat/programmi.toml
     backup=$(sudo mktemp -d /usr/share/tumas/compat/.prova-lista.XXXXXX)
     trap 'if sudo test -e "$backup/programmi.toml"; then
       sudo mv -- "$backup/programmi.toml" "$file"
     fi
     sudo rmdir -- "$backup"' EXIT
     trap 'exit 1' HUP INT TERM
     sudo mv -- "$file" "$backup/programmi.toml"
     if uscita=$(tumas compat list 2>&1); then
       exit 1
     fi
     printf '%s\n' "$uscita" | grep -F 'File dei programmi non trovato'
   ) && tumas compat list
   ```

9. Usa un PC o una VM con Windows sullo stesso disco. Esegui
   `tumas compat dualboot` con e senza `--json` come utente normale. Verifica
   che non compaiano richieste di password. Confronta i risultati con `lsblk`
   e `timedatectl`.

   ```sh
   tumas compat dualboot
   tumas compat dualboot --json
   lsblk -J -b -o NAME,PATH,SIZE,FSTYPE,PARTTYPE,LABEL,MOUNTPOINTS
   timedatectl show -p LocalRTC --value
   ```

   Verifica `Windows: rilevato` se `lsblk` mostra una partizione riservata
   Microsoft (GUID `E3C9E316-0B5C-4DB8-817D-F92DF00215AE`, senza distinzione
   tra maiuscole e minuscole) o una partizione BitLocker. Se trovi solo
   partizioni NTFS diverse da quelle di ripristino, verifica
   `Windows: non rilevato`.

   Verifica che una partizione di ripristino con `PARTTYPE`
   `DE94BBA4-06D1-4D40-A16A-BFD50179D6AC` sia assente dagli elenchi NTFS e
   BitLocker in entrambi i formati, anche con il GUID in maiuscolo e con
   filesystem BitLocker. Con la sola partizione di ripristino verifica
   `Windows: rilevato` e `NTFS: nessuna`.

   Per ogni partizione NTFS controlla percorso, etichetta (o
   `senza etichetta`), dimensione leggibile e il primo punto di montaggio
   disponibile, oppure `non montata`. Per ogni partizione BitLocker controlla
   percorso e dimensione, oltre alla nota sullo sblocco in Dolphin con la
   password o la chiave di ripristino.

   Verifica `Orologio: ora locale` se `LocalRTC` vale `yes` e `Orologio: UTC`
   se vale `no`. Se Windows è rilevato e l'orologio è in UTC, verifica il
   consiglio di usare l'ora locale. Se ci sono partizioni NTFS, verifica il
   consiglio di disattivare l'Avvio rapido di Windows.

   Nel JSON controlla i booleani `windows` e `orologio_locale` e gli array
   `ntfs` e `bitlocker`. Ogni voce NTFS ha `percorso`, `etichetta`,
   `dimensione` e `montaggio`. I campi `etichetta` e `montaggio` valgono
   `null` se il dato manca. Ogni voce BitLocker ha `percorso` e `dimensione`.

   Ripeti su una VM senza Windows e senza partizioni NTFS o BitLocker.
   Verifica `Windows: non rilevato`, `NTFS: nessuna` e `BitLocker: nessuna`.
   Nel JSON, `windows` vale `false` e i due array sono vuoti.

   Se `lsblk` o `timedatectl` manca, fallisce o restituisce un risultato non
   valido, verifica `sconosciuto` nel testo e `null` nel JSON per le voci
   interessate. L'avviso sullo standard error indica il motivo e il codice
   d'uscita è 0. Per simulare questi casi, usa `TUMAS_LSBLK` e
   `TUMAS_TIMEDATECTL` per indicare eseguibili alternativi in una build con
   `debug_assertions` attivo. L'immagine ignora queste variabili.

   Il comando opera in sola lettura. Non monta partizioni e non modifica il
   sistema.

10. Nella VM Tumas OS con Wine 11, esegui `tumas compat add`. Verifica che
    mostri `vcredist` e `dotnet`, le licenze e la nota sui dati d'uso di .NET.
    Ripetilo con la rete disconnessa e controlla che l'elenco sia identico.
    Sempre senza rete, esegui `tumas compat add --json`. Verifica che il JSON
    contenga `vcredist` e `dotnet`, nell'ordine, con `nota` a `null` per
    `vcredist` e la frase sui dati d'uso per `dotnet`. Controlla che
    `destinazione` usi `WINEPREFIX` se impostata e non vuota e `~/.wine` negli
    altri casi. Ripeti senza Wine e verifica che l'elenco sia identico.
11. Da un terminale, esegui `tumas compat add vcredist dotnet` come utente
    normale. Controlla i file, le licenze e la destinazione nel riepilogo.
    Premi Invio per rifiutare. Verifica che compaia `Installazione annullata.`
    con codice 1 e che non partano scaricamenti.
12. Con la rete attiva, ripeti il comando e rispondi `s`. Verifica che
    installi prima Visual C++ e poi .NET, entrambi prima x64 e poi x86.
    Controlla le quattro righe `Scaricamento di …` e una riga di
    configurazione di Wine dopo i due installatori di ciascun componente.
    Con `WINEDEBUG` non definita e installazione riuscita, verifica l'assenza di
    `fixme:`, `err:`, `MESA-EGL:` e `wine: created…` nel terminale e nel riquadro di
    Tumas Center. Con `WINEDEBUG=fixme-all` verifica che si vedano i messaggi di Wine.

    In un prefisso nuovo, prova ad avviare con Wine PHP per Windows 8.6 x64
    e x86 oppure PHP 8.5 x64. Verifica che fallisca prima dell'installazione
    delle librerie di Microsoft e che parta nello stesso prefisso dopo
    `tumas compat add vcredist --accept-license`. Prova anche ILSpy 10.1,
    un programma WPF per .NET 10. Prima del comando ILSpy non si apre,
    perché manca .NET Desktop 10. Dopo
    `tumas compat add dotnet --accept-license` si apre nello stesso prefisso.
    Avvia i programmi senza variabili d'ambiente
    aggiuntive per .NET o per il caricamento delle librerie.

    Verifica con `wine reg query` i valori in `HKCU\Software\Wine\DllOverrides`,
    `HKCU\Environment` e `HKCU\Software\Wine\Fonts\Replacements`. Chiudi e
    riapri i programmi Windows che erano già aperti e verifica che funzionino
    senza riavviare il PC. Ripeti `tumas compat add vcredist dotnet --accept-license`
    nello stesso prefisso e verifica che riesca anche quando l'installatore
    segnala con il codice 102 che è presente una versione più recente.
13. Esegui `tumas compat add vcredist </dev/null` e verifica che chieda di
    usare `--accept-license` senza scaricare. Ripeti con
    `tumas compat add vcredist --accept-license </dev/null` e verifica che
    mostri il riepilogo e installi senza chiedere conferma.
14. Nella VM, esegui `sudo tumas compat add vcredist --accept-license`.
    Verifica che si fermi prima di usare Wine o scaricare file e chieda di
    eseguire il comando come utente normale.

## Windows in macchina virtuale

Esegui le prove in una VM Tumas OS con `tumas` nel `PATH`, come utente
normale. Per la prova con virtualizzazione attiva, configura l'hypervisor
affinché esponga le estensioni di virtualizzazione alla VM. Per ripetere la
prova con la virtualizzazione spenta, usa un hypervisor che permetta di
avviare la VM anche senza tali estensioni sul PC.

1. Su un PC con virtualizzazione attiva nel BIOS o UEFI, esegui nella VM
   `tumas compat vm` e verifica `Virtualizzazione: attiva`. Confronta il
   risultato con `grep -m1 '^flags' /proc/cpuinfo` nella VM e cerca il token
   `vmx` o `svm`.
2. Con la virtualizzazione spenta nel BIOS o UEFI, ripeti il comando e
   verifica `Virtualizzazione: non attiva` e il consiglio di attivare VT-x
   o AMD-V nel BIOS o UEFI.
3. Esegui il comando in una VM con meno di 8 GiB di RAM totale e verifica
   `insufficiente` e il consiglio di avere almeno 8 GiB. Ripeti con una RAM
   totale da 8 GiB inclusi a meno di 16 GiB e verifica `sufficiente` e la
   nota che la RAM basta appena. Confronta il risultato con il valore di
   `MemTotal` mostrato da `grep '^MemTotal:' /proc/meminfo` nella VM.
4. Con WinBoat, Podman, podman-compose e FreeRDP (`xfreerdp` o
   `sdl-freerdp`) installati e disponibili nel `PATH`, verifica che ognuno
   risulti `presente`. Con `xfreerdp` disponibile, ripeti la prova usando un
   `PATH` temporaneo che nasconde WinBoat solo a questo comando.

   ```sh
   cartella=$(mktemp -d)
   tumas=$(command -v tumas)
   for programma in podman podman-compose xfreerdp df; do
     ln -s "$(command -v "$programma")" "$cartella/$programma"
   done
   PATH="$cartella" "$tumas" compat vm
   rm -rf "$cartella"
   ```

   Verifica `WinBoat: non presente` e
   `Consiglio: installa i programmi mancanti: WinBoat.`. Verifica che la riga
   finale inizi con `Pronto per Windows in macchina virtuale: no` e che
   l'elenco dei mancanti contenga solo `winboat`.
5. Esegui `tumas compat vm --json` e usa un parser JSON per verificare le
   chiavi `virtualizzazione`, `kvm`, `ram_byte`, `ram_livello`,
   `spazio_libero_byte`, `programmi`, `pronto`, `mancanti`. Se hai `jq`, puoi
   controllare due delle chiavi con questo comando.

   ```sh
   tumas compat vm --json | jq -e 'has("ram_livello") and has("mancanti")'
   ```
6. Verifica che `tumas compat vm` e `tumas compat vm --json` non chiedano la
   password di amministratore. Con almeno un controllo non soddisfatto,
   esegui i due comandi senza pipe e controlla `echo "$?"` subito dopo
   ciascuno. Entrambi devono uscire con codice 0.

Il riepilogo testuale riporta sempre `Nota: Windows e la licenza non sono inclusi.`
Chi usa la macchina virtuale deve procurarsi a parte l'immagine di Windows e
la licenza.

## Migrazione da Windows

Usa un PC o una VM con Windows sullo stesso disco e un account Tumas OS di
prova con destinazioni XDG vuote. Prepara nel profilo Windows di prova dei
file in `Documents` e in almeno un'altra cartella supportata, file locali in
OneDrive, un collegamento simbolico, `desktop.ini` e `thumbs.db`. Nei comandi
di copia, imposta `profilo` al percorso assoluto `.../Users/NOME` trovato al
punto 1.

1. Monta la partizione NTFS in sola lettura. Esegui `tumas migrate find` e
   `tumas migrate find --json` come utente normale e verifica che non vengano
   richieste password. Verifica i profili, l'esclusione di `Default`,
   `Default User`, `All Users`, `Public` e `defaultuser0` e il rilevamento di
   `OneDrive/Desktop` e `OneDrive/Scrivania`, `OneDrive/Documents` e
   `OneDrive/Documenti`, `OneDrive/Pictures` e `OneDrive/Immagini`.
   Prova prima con i soli nomi italiani, poi con entrambi i nomi di ogni
   coppia. Verifica che il testo ripeta l'etichetta per i due percorsi e che
   testo e JSON elenchino i nomi nell'ordine indicato.
   Per ogni cartella, imposta `cartella` al percorso riportato e
   confronta il numero di file e il totale dei byte nel JSON con questi
   comandi. Il totale considera la dimensione apparente dei soli file normali.

   ```sh
   find "$cartella" -type f -printf '.\n' | wc -l
   find "$cartella" -type f -print0 |
     du --files0-from=- --apparent-size --block-size=1 --count-links --total | tail -n 1
   ```

2. Con una partizione NTFS non montata e una partizione BitLocker, confronta
   `lsblk -o PATH,FSTYPE,MOUNTPOINTS` prima e dopo `tumas migrate find` e
   verifica che i montaggi rimangano uguali. Controlla che il consiglio per
   NTFS proponga Dolphin o `udisksctl mount -b PERCORSO -o ro` con il
   percorso reale della partizione. Per BitLocker verifica il consiglio di
   sbloccarla in Dolphin con la password o la chiave di ripristino.
   Dopo lo sblocco in Dolphin, riesegui `tumas migrate find` e verifica che la
   partizione esca dall'elenco BitLocker e che il suo contenuto compaia come NTFS.
   Verifica che una partizione di ripristino con `PARTTYPE`
   `DE94BBA4-06D1-4D40-A16A-BFD50179D6AC` sia assente dagli elenchi NTFS e
   BitLocker e che i suoi profili non compaiano anche se è montata.

3. Esegui `tumas migrate copy --from "$profilo" --dry-run`. Confronta gli elenchi
   ordinati prodotti da `find` sulle destinazioni XDG prima e dopo e verifica
   che non compaiano file o cartelle. Confronta i conteggi della simulazione
   con i file normali nelle cartelle di origine, escludendo i file saltati.

4. Nella destinazione XDG `DOCUMENTS`, crea un file con lo stesso nome di un
   file in `Documents` e con contenuto diverso. Registra il contenuto e la
   data di modifica del file di destinazione. Esegui
   `tumas migrate copy --from "$profilo"` e verifica che il file già presente
   abbia mantenuto contenuto e data. Confronta la data di modifica dei file
   copiati e degli originali con `stat -c '%y'`. Verifica che il collegamento
   simbolico, `desktop.ini` e `thumbs.db` siano assenti dalla destinazione.

5. Ripeti `tumas migrate copy --from "$profilo"`. Verifica `Copiati: 0` e che
   `Già presenti` conti tutti i file copiabili. Confronta elenchi, contenuti e
   date di modifica prima e dopo la seconda copia.

6. Usa di nuovo destinazioni XDG vuote ed esegui
   `tumas migrate copy --from "$profilo" --folders documents`. Verifica che
   venga copiata solo `Documents`. Verifica che il comando restituisca un
   errore con `--folders inesistente` o con `--from` che indica una cartella
   inesistente. Per provare il rifiuto di una destinazione dentro la
   sorgente, esegui i comandi seguenti e verifica che il messaggio indichi
   che la destinazione è dentro la cartella di partenza.

   ```sh
   config_vuota=$(mktemp -d)
   HOME="$profilo" XDG_CONFIG_HOME="$config_vuota" \
     tumas migrate copy --from "$profilo" --folders documents --dry-run
   rmdir "$config_vuota"
   ```

7. Nel profilo di prova usa una cartella `OneDrive` reale con almeno una
   cartella reale tra `Desktop` e `Scrivania`, `Documents` e `Documenti`,
   `Pictures` e `Immagini`. Inserisci file
   con nomi univoci per poterli cercare nella destinazione. Esegui
   `tumas migrate copy --from "$profilo"` con e senza `--dry-run`. In entrambi i
   casi verifica che il riepilogo termini con queste due righe, qui per
   `Desktop` e `Documents`.

   ```text
   Attenzione: le cartelle di OneDrive non vengono copiate: OneDrive/Scrivania, OneDrive/Documenti
   Copiale a mano con Dolphin da PERCORSO
   ```

   Verifica che `PERCORSO` sia il percorso di `OneDrive` nel profilo e
   che nessun file di OneDrive finisca nelle destinazioni XDG. Seleziona
   con `--folders` una sola delle cartelle presenti in OneDrive e verifica
   che l'avviso elenchi solo quella. Ripeti con i soli nomi italiani e poi
   con entrambi i nomi di ogni coppia. Verifica che l'avviso mostri ogni
   etichetta una sola volta e che, con `--json`, `onedrive_non_copiate`
   contenga tutti i percorsi completi selezionati nell'ordine indicato.
   Con `--folders music` verifica che l'avviso sia assente e la lista sia
   `[]`. Infine ripeti senza filtro con `OneDrive`
   assente e con `OneDrive` come collegamento simbolico nel profilo di
   prova. In entrambi i casi le due righe devono essere assenti e la lista
   JSON deve essere vuota. Senza `--onedrive` verifica che il JSON abbia sette chiavi e che
   `onedrive_solo_cloud` e `onedrive_omonimi` siano assenti.

8. Riparti da destinazioni XDG vuote. Esegui `tumas migrate copy --from "$profilo"
   --onedrive`. Verifica che i file del punto 7 arrivino nelle destinazioni
   XDG anche se manca la cartella locale e che l'avviso precedente sia assente.

   - Su destinazioni vuote prova `--folders documents` e verifica che copi
     solo Documenti, anche da entrambi i nomi OneDrive. Con
     `--folders music,videos,downloads` verifica la sola copia locale.
   - Da Windows, rendi un file di OneDrive disponibile solo online usando
     «Libera spazio». Esegui prima `--onedrive --dry-run --json` e poi
     `--onedrive --json`. Verifica che la simulazione lasci intatte le
     destinazioni e che i JSON differiscano solo per `prova`. Il segnaposto
     deve comparire in `onedrive_solo_cloud` ed essere escluso da copia, byte
     ed errori. Verifica nel testo l'invito ad aprirlo in Windows o scaricarlo.
   - Con lo stesso nome nel profilo locale e in OneDrive verifica che venga
     copiato il file locale e segnalato l'omonimo. Crea inoltre due file nella
     destinazione con lo stesso nome di due file OneDrive. Verifica che
     entrambi conservino il contenuto. Quello di dimensione diversa deve
     apparire in `onedrive_omonimi`, quello della stessa dimensione con
     contenuto diverso deve contare come «Già presenti».
   - Verifica che dopo `"onedrive_non_copiate": []` il JSON includa
     `onedrive_solo_cloud` e `onedrive_omonimi`, con gli stessi percorsi
     ordinati del testo. Con OneDrive assente o come collegamento simbolico
     verifica che le liste siano vuote e la copia locale riesca senza avvisi.
   - Ripeti la copia vera e verifica `Copiati: 0` e che gli elenchi, i
     contenuti e le date di modifica restino invariati.

   Si copiano solo Scrivania, Documenti e Immagini di `OneDrive`. Le altre
   cartelle e OneDrive aziendale (per esempio `OneDrive - Azienda`) sono
   esclusi. I file scaricati solo in parte non sono riconosciuti. Prova con
   un vero disco di Windows su un PC reale.

Le prove con eseguibili alternativi tramite `TUMAS_XDG_USER_DIR` e `TUMAS_DF`
richiedono una build con `debug_assertions` attivo. L'immagine ignora queste
variabili.

## Diagnosi del PC

Esegui le prove come utente normale in una VM Tumas OS e ripetile su un PC
reale con Tumas OS. In entrambi gli ambienti `tumas` deve essere nel `PATH`.

1. Esegui `tumas hardware`. Confronta le schede grafiche, la rete cablata, il
   Wi-Fi, l'audio e i controller dei dischi con `lspci -k`, verificando anche
   i driver in uso. Confronta il kernel con `uname -r`.
   In una VM individua con `lspci -vmmnnk` un controller SCSI o un disco
   virtio con `Class` che termina in `[0100]`. Verifica che compaia come
   `Disco` nel testo e nel JSON, senza avvisi relativi al dispositivo
   anche se è privo di driver.
2. Confronta lo stato di Secure Boot con `mokutil --sb-state`. Quando è
   spento, verifica che in fondo al riepilogo compaia `Secure Boot è spento.`.
3. Esegui `systemd-detect-virt`. Nella VM, il valore restituito (per esempio
   `kvm`) deve comparire dopo `Macchina virtuale:`. Sul PC reale il rilevatore
   restituisce `none` con codice 1 e il riepilogo mostra
   `Macchina virtuale: nessuna`.

   Ripeti la prova in una VM senza accelerazione, per esempio QEMU in
   emulazione software. `systemd-detect-virt` deve restituire `qemu`.
   Verifica che `tumas hardware` mostri `Macchina virtuale: qemu` e che
   l'avviso seguente compaia una sola volta in fondo al riepilogo. Verifica
   che compaia una sola volta anche come ultimo elemento dell'array `avvisi`
   di `tumas hardware --json`.

   ```text
   Macchina virtuale emulata senza accelerazione hardware: il sistema è lento. Attiva l'accelerazione (KVM, WHPX o Hypervisor.framework) o, se il processore è diverso, usa una scheda video virtio con OpenGL (VirGL).
   ```

   Verifica che l'avviso non compaia in nessuno dei due formati con `kvm`
   (VM accelerata), VMware (`vmware`), Hyper-V (`microsoft`) o Mac (`apple`).
4. Verifica che il riepilogo mostri `UEFI` se `test -d /sys/firmware/efi`
   riesce e `BIOS` altrimenti. Il TPM deve risultare `presente` se
   `test -e /sys/class/tpm/tpm0` riesce e `assente` altrimenti.
5. Esegui `tumas hardware --json` e usa un parser JSON per verificare che
   l'oggetto contenga le chiavi `sistema`, `versione`, `kernel`, `processore`,
   `processori_logici`, `ram_byte`, `uefi`, `secure_boot`, `tpm`, `virtuale`,
   `dispositivi` e `avvisi`. Se `jq` è disponibile, puoi verificare tutte le
   chiavi con questo comando.

   ```sh
   tumas hardware --json | jq -e 'has("sistema") and has("versione") and
     has("kernel") and has("processore") and has("processori_logici") and
     has("ram_byte") and has("uefi") and has("secure_boot") and has("tpm") and
     has("virtuale") and has("dispositivi") and has("avvisi")'
   ```

6. Controlla che nell'uscita testuale e in quella JSON non compaiano il nome
   del PC (`hostname`), il nome utente (`id -un`), gli indirizzi MAC
   elencati da `ip link` o il percorso della home (`$HOME`). Per esempio,
   `tumas hardware | grep -F "$(hostname)"` non deve trovare corrispondenze.
7. Nascondi i comandi esterni dal `PATH` per provare il caso dei dati
   sconosciuti. Su Tumas OS `/usr` è in sola lettura. Usa una cartella vuota
   e lascia installati tutti i pacchetti.

   ```sh
   (
     tumas=$(command -v tumas) || exit 1
     cartella=$(mktemp -d) || exit 1
     esito=0
     PATH=$cartella "$tumas" hardware || esito=$?
     printf 'Codice di uscita: %s\n' "$esito"
     rm -rf "$cartella"
   )
   ```

   Verifica che compaiano `Dispositivi: sconosciuto`,
   `Secure Boot: sconosciuto` e `Macchina virtuale: sconosciuto` e che il
   codice di uscita stampato sia 0.

Il comando non richiede privilegi e non modifica il sistema.

## Librerie su richiesta

Usa una macchina virtuale Tumas OS con accesso a Internet e con `tumasd` e la
politica polkit aggiornati. Esegui i comandi da una sessione normale.

1. Esegui `tumas libs` e controlla che mostri gli stessi gruppi di
   `tumas libs list`.
2. Esegui `tumas libs install compat java` e autorizza l'operazione. Controlla
   l'elenco dei pacchetti, il messaggio sullo scaricamento e lo stato
   «pronto, serve un riavvio» per entrambi i gruppi.
3. Riavvia e verifica che entrambi i gruppi risultino «installato». Avvia
   una AppImage di prova del vecchio tipo, che richiede FUSE 2, e controlla che
   si avvii senza errori su `libfuse.so.2` o `fusermount`. Controlla che
   `java -version` risponda: risponde anche senza il gruppo, perché la parte di
   Java senza finestre è già nell'immagine. Per provare il gruppo serve un
   programma Java con una finestra.
4. Con i gruppi installati e un aggiornamento disponibile, esegui
   `tumas update`, riavvia e verifica che i gruppi funzionino ancora. Questa
   prova dipende da T-066. Se la VM usa una versione precedente, annota
   l'esito indicando la versione in uso.
5. Esegui `tumas libs remove compat java` e autorizza l'operazione. Verifica
   lo stato «tolto al prossimo riavvio», riavvia e controlla che entrambi
   risultino «non installato».
6. Prova `tumas libs install winetricks`. Il comando deve elencare i nomi
   validi e uscire con un errore, senza aprire la finestra di autorizzazione.
7. Esegui `tumas libs install compat` e annulla l'autorizzazione. Controlla
   che l'operazione venga negata e che lo stato di `compat` resti invariato.
8. Se hai `compat` senza `fuse`, verifica con `tumas libs list` che lo stato
   sia «installato in parte». Esegui `tumas libs install compat` e autorizza
   l'operazione. Controlla che l'elenco mostri «pronto, serve un riavvio» e
   l'avviso finale «Alcune modifiche saranno attive dopo il riavvio.»
   Dopo il riavvio, verifica che `compat` risulti «installato».

## Report per l'assistenza

1. In una VM Tumas OS, esegui `TUMAS_LINGUA=it tumas report` come utente normale.
   Assegna a `file` il percorso stampato. Controlla che il file sia nella home
   e si chiami `tumas-report-AAAAMMGG-HHMMSS.txt`. `stat -c '%a %n' "$file"` deve mostrare `600`.
2. Verifica l'ordine delle dieci sezioni indicato nel README. Con dati fittizi,
   controlla che nome utente, nome completo, nome del PC, IP, MAC, email e
   machine-id lascino posto a `<user>`, `<host>`, `<ip>`, `<mac>`, `<email>` e
   `<machine-id>`. Se presenti, i nomi delle reti devono diventare `<network>`.
3. Prova `tumas report --output "$file"`, poi crea un collegamento
   con `ln -s "$file" "$link"` e prova `tumas report --output "$link"`.
   Verifica l'uscita 1 in entrambi i casi e controlla che file e link siano intatti.
4. Esegui `TUMAS_LINGUA=en tumas report --output support.txt` in una cartella
   di prova. Controlla percorso, permessi, intestazione, titoli e messaggi.
   Verifica anche `tumas report -h` in italiano e in inglese.
5. Ripeti come utente senza accesso al journal di sistema. Controlla che le sezioni
   degli avvii riportino l'uscita di `journalctl`, compresi eventuali messaggi di
   accesso negato, e che il report si scriva con uscita 0.

## Tumas Center

Esegui le prove in una VM Tumas OS con Tumas Center installato e una
sessione Plasma attiva.

1. **Avvio dal menu.** Apri «Tumas Center» dal menu delle applicazioni.
   Verifica che la finestra abbia il titolo «Tumas Center» e che il menu
   laterale mostri Sistema, Aspetto, Aggiornamenti e Applicazioni.

2. **Pagina Sistema.** Confronta immagine avviata, versione, digest
   abbreviato, aggiornamento pronto e disponibilità del ritorno alla
   versione precedente con il comando seguente.

   ```sh
   tumas status --json
   ```

   Premi «Aggiorna informazioni» e verifica che la pagina rilegga lo
   stato. Nell'immagine `TUMAS_COMANDO` viene ignorata. Il test automatico
   `tst_comandotumas` (`ctest`) copre il caso «Comando non trovato».

3. **Cambio di palette.** In Aspetto scegli una palette. Premi «Chiaro»,
   «Scuro» e «Automatico», uno alla volta. Verifica che il tema di Plasma
   cambi subito senza richiesta di password. Confronta le palette con
   `tumas theme list` e il cambio di tema con questi comandi,
   sostituendo `PALETTE` con il nome selezionato.

   ```sh
   tumas theme set PALETTE light
   tumas theme set PALETTE dark
   tumas theme set PALETTE auto
   ```

4. **Tema di avvio.** In «Avvio e accesso» prova «Chiaro» e «Scuro».
   Alla richiesta della password di amministratore, annulla e verifica che
   compaia un errore. Ripeti inserendo la password. Verifica il messaggio
   di esito e, dopo il riavvio, controlla il tema della schermata di accesso.
   Le due scelte corrispondono a `tumas theme boot PALETTE light` e
   `tumas theme boot PALETTE dark`.

5. **Aggiornamento e ritorno.** Parti con un aggiornamento disponibile.
   Premi «Aggiorna il sistema», conferma con «Aggiorna» e inserisci la
   password di amministratore. Verifica che il messaggio ricordi il
   riavvio e che il comando seguente mostri l'aggiornamento pronto.

   ```sh
   tumas status
   ```

   Dopo il riavvio torna in Aggiornamenti. Quando è disponibile una
   versione precedente, premi «Torna alla versione precedente», conferma
   con «Torna indietro» e inserisci la password di amministratore.
   Verifica il messaggio di esito e controlla la versione dopo il riavvio.
   Se non è disponibile una versione precedente, verifica che il pulsante
   sia disattivato.

6. **Installazione e rimozione.** In Applicazioni cerca un'app pubblica
   di Flathub, per esempio Calcolatrice di GNOME (`org.gnome.Calculator`).
   Copia l'identificativo nel campo «ID dell'applicazione», premi
   «Installa» e conferma con «Installa». Controlla che l'app compaia
   nell'elenco. Premi «Rimuovi» sulla sua riga, conferma con «Rimuovi» e
   verifica che la riga scompaia. Dopo la conferma grafica, `--yes` evita
   un'altra conferma di Flatpak. Annota quando polkit chiede la password.

7. **Senza rete.** Scollega la rete della VM. Prova a cercare e a
   installare un'app che Flatpak debba ancora scaricare. Verifica che
   compaia un errore in italiano per l'installazione e, se la ricerca
   fallisce, anche per la ricerca. Flatpak può ancora cercare nel
   catalogo locale. Verifica che Tumas Center resti utilizzabile.
   Esci dalla pagina Applicazioni e riaprila. Controlla che l'elenco
   delle app installate continui a funzionare. Ricollega la rete.

8. **Icone e controlli.** Apri Tumas Center e Tumas Benvenuto e verifica
   che l'icona di Tumas OS compaia nella barra delle applicazioni e nella
   finestra di entrambi. Nel menu laterale di Tumas Center controlla le
   icone di Sistema, Aspetto, Aggiornamenti e Applicazioni. Nelle pagine
   Aspetto di entrambe le app verifica che i pallini non spuntati siano
   visibili e che le palette abbiano nomi leggibili, per esempio «Tumas IT».
   Dopo aver applicato una palette in Benvenuto, verifica il nome anche
   nella pagina finale. Per le caselle non spuntate, verifica che siano
   visibili nella pagina delle app consigliate durante la prova di
   installazione nella sezione [Tumas Benvenuto](#tumas-benvenuto).

9. **Programmi Windows.** Apri «Programmi Windows». Confronta «Dual boot
   con Windows» con `tumas compat dualboot` e «Windows in macchina
   virtuale» con `tumas compat vm`. Scegli un'app non installata fra Bottles,
   Steam e Heroic, premi il suo pulsante «Installa» e conferma. Verifica
   che compaia il messaggio di riuscita, che lo stato indichi l'app come
   installata e che il suo pulsante di installazione scompaia.
   Nella sezione «Componenti di Microsoft per Wine», premi «Installa» accanto
   a `vcredist`, controlla licenza, dimensione, destinazione e provenienza
   Microsoft nella finestra di conferma, seleziona «Ho letto e accetto la
   licenza» e conferma. Verifica il messaggio di riuscita e il risultato con i
   controlli già descritti per `tumas compat add`.

## Tumas Benvenuto

Esegui le prove in una VM Tumas OS con Tumas Benvenuto e Tumas Center installati.

1. **Primo accesso dopo Plasma Setup.** Crea un account con Plasma Setup.
   Esci e accedi con il nuovo account. Verifica che la procedura parta da sola
   con il titolo «Benvenuto in Tumas OS». Controlla che la pagina iniziale
   spieghi cosa farà la procedura.

2. **Sessione di Plasma Setup.** Nella sessione temporanea con
   `USER=plasma-setup`, verifica che la procedura resti chiusa all'accesso e
   anche quando provi ad aprirla dal menu.

3. **Cambio di palette.** In Aspetto scegli una palette. Prova «Chiaro»,
   «Scuro» e «Automatico». Premi «Applica» per ogni variante e verifica il
   cambio di tema senza richiesta di password. Confronta il risultato con i
   comandi seguenti, sostituendo `PALETTE` con il nome selezionato. Prova
   anche «Salta» e verifica che passi alle app consigliate.

   ```sh
   tumas theme set PALETTE light
   tumas theme set PALETTE dark
   tumas theme set PALETTE auto
   ```

4. **Installazione di due app.** Scegli due app consigliate e premi «Installa
   le app scelte». Verifica l'avanzamento una app alla volta e l'esito di
   ciascuna. Il comando usa `--yes` per saltare la conferma di Flatpak.
   Annota quando polkit chiede la password. Controlla che entrambe
   le app compaiano nell'elenco.

   ```sh
   tumas list
   ```

5. **Senza rete.** Scollega la rete. Seleziona per prima un'app che Flatpak
   deve ancora scaricare e aggiungine un'altra alla coda. Avvia
   l'installazione e verifica che compaia un errore in italiano per la prima
   app, che la coda prosegua e che la pagina resti utilizzabile al termine.
   Ricollega la rete.

6. **Non riparte al secondo accesso.** Completa la procedura con «Inizia».
   Verifica che la finestra si chiuda e che il file
   `~/.config/tumas/benvenuto-fatto` esista. Esci e rientra. La procedura
   deve restare chiusa.

7. **Si riapre dal menu.** Apri «Benvenuto in Tumas OS» dal menu. Verifica
   che la procedura si riapra grazie a `--sempre`. Premi «Inizia» nella
   pagina finale e verifica che il file resti presente e che la procedura
   resti chiusa al prossimo accesso.

8. **Apri Tumas Center.** Nella pagina finale premi «Apri Tumas Center».
   Verifica che Tumas Center si apra e che il Benvenuto resti aperto.

## Verificato

Verificato il 09/12/2026 in una costruzione di prova dell'immagine.
La cartella `/etc/plasmalogin.conf.d` esiste e `tumasd` vi scrive
`50-tumas-palette.conf`.

```sh
ls -ld /etc/plasmalogin.conf.d
```
