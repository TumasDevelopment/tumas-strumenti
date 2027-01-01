# tumas-strumenti

Strumenti di sistema di Tumas OS (Fase 3 del piano, `tumas-docs/PIANO.md`):

- **`tumas`**: il comando da terminale (`version`, `status`, `theme`, `update`, `rollback`, `install`, `remove`, `list`, `search`, `compat`, `migrate`, `hardware`, `codec`, `libs`, `report`);
- **`tumasd`**: il servizio di sistema su D-Bus, con le autorizzazioni di polkit (dal giro 0.3.2).

Linguaggio: Rust (toolchain di Fedora, 1.100). Le librerie usate sono fissate in `Cargo.lock`;
ogni libreria nuova va approvata prima di essere aggiunta.

I binari vengono compilati nell'immagine di Tumas OS (`tumas-image`), in una fase di
costruzione separata del Containerfile.

## Lingua

I nomi dei comandi e delle opzioni, le varianti del tema e i valori di
`--folders` sono in inglese in entrambe le lingue. I vecchi nomi italiani
sono stati rimossi senza alias.

Per scegliere la lingua dei messaggi e dell'aiuto, imposta `TUMAS_LINGUA=it`
oppure `TUMAS_LINGUA=en`. `tumas` controlla, in ordine, `TUMAS_LINGUA`,
`LC_ALL`, `LC_MESSAGES` e `LANG`. Usa il primo valore che inizia per `it` o
`en`, senza distinguere maiuscole e minuscole. Se nessun valore corrisponde,
usa l'inglese. Il secondo esempio presuppone che le variabili con precedenza
maggiore siano assenti o abbiano un prefisso diverso da `it` e `en`.

```sh
TUMAS_LINGUA=it tumas status
LANG=it_IT.UTF-8 tumas --help
```

Le chiavi e i valori strutturali del JSON restano identici nelle due lingue.
I campi di testo libero possono seguire la lingua selezionata, come i
messaggi dell'array `avvisi` di `tumas hardware --json`. La tabella di
`tumas list` mantiene l'intestazione `ID\tNome\tVersione\tOrigine`
(`\t` indica una tabulazione) e il segnaposto `sconosciuta`. I numeri nei
riepiloghi leggibili usano la virgola decimale in entrambe le lingue.

I messaggi restituiti da `tumasd` e le interfacce di Tumas Center e Tumas
Benvenuto restano in italiano. Le app possono mostrare anche l'output di
`tumas`, che segue la lingua scelta per il comando. Le etichette dei
riepiloghi e gli esempi di messaggi più sotto sono riportati in italiano.

## Comandi disponibili

```sh
tumas version
tumas --version
tumas -V
```

`tumas version` legge `/etc/os-release` e stampa `Nome: ...` da `PRETTY_NAME`
e `Versione: ...` da `IMAGE_VERSION`, con `VERSION_ID` come ripiego se
`IMAGE_VERSION` manca.
Per i test, `TUMAS_OS_RELEASE` può indicare un file alternativo.

`tumas --version` e `tumas -V` stampano su una sola riga il nome del comando
e la versione del pacchetto Cargo, per esempio `tumas 0.3.2`, ed escono con
codice 0.

```sh
tumas status
tumas status --json
```

In sola lettura, esegue `rpm-ostree status --json` e mostra l'immagine avviata,
la versione, il digest breve (i primi 12 caratteri del digest dell'immagine dopo `sha256:`, o del `checksum` se il digest manca), l'eventuale
aggiornamento preparato per il prossimo avvio e la disponibilità del ritorno alla
versione precedente. L'opzione `--json` stampa lo stesso riepilogo in formato JSON.
Per i test, `TUMAS_RPM_OSTREE` può indicare un eseguibile alternativo.

```sh
tumas theme list
tumas theme set PALETTE light
tumas theme set PALETTE dark
tumas theme set PALETTE auto
```

`theme list` mostra le palette `tumas-it`, `solarized`, `tumas-net`, `tumas-org`
e `tumas-contrasto` (Tumas Alto Contrasto).
Sostituisci `PALETTE` con uno di questi nomi. `set` cambia il tema globale di
Plasma e lo sfondo del blocco schermo. Con `auto`, il comando applica subito
la variante chiara dalle 07:00 incluse alle 19:00 escluse, secondo l'ora locale.
Nelle altre ore applica la variante scura. Da quel momento Plasma cambia variante
da solo all'alba e al tramonto. `light` e `dark` spengono il cambio automatico.

```sh
tumas update
tumas rollback
```

`update` prepara l'aggiornamento di Tumas OS per il prossimo avvio.
`rollback` prepara il ritorno alla versione precedente per il prossimo avvio.

Se hai aggiunto pacchetti con `rpm-ostree install`, `update` usa
`rpm-ostree upgrade` e li conserva. L'aggiornamento può fallire se i pacchetti
di Fedora sono più avanti dell'immagine, e in quel caso il sistema resta com'è.
`update` usa `rpm-ostree upgrade` anche per conservare una modifica già in
attesa del riavvio, come un tema di avvio appena scelto.
Se non ci sono novità, `update` lo dice e puoi continuare senza riavviare
quando non ci sono modifiche in attesa.

`rollback` funziona anche con i pacchetti aggiunti. Ripristina la versione
precedente con i pacchetti che aveva e scarta le modifiche in attesa del riavvio.

Se hai scelto la versione precedente dal menu di avvio, `tumas rollback` la
rende predefinita. Esegui il comando una volta sola e riavvia. Ripeterlo prima
del riavvio annulla il ritorno.

```text
tumas theme boot PALETTE light|dark
```

`theme boot` imposta il tema di avvio e lo sfondo della schermata di accesso.
Scegli una palette tra `tumas-it`, `solarized`, `tumas-net` e `tumas-org`
e una delle due varianti, `light` o `dark`. `tumas-contrasto` è riservata al desktop.

`update`, `rollback` e `theme boot` chiamano `tumasd` sul bus D-Bus di sistema.
Polkit chiede l'autorizzazione di amministratore. `theme set` resta senza
privilegi e funziona senza passare da `tumasd`.

### Applicazioni Flatpak

```text
tumas install ID [--yes]
tumas remove ID [--yes]
tumas list
tumas search TEXT
```

`install` installa l'applicazione `ID` dal remoto Flathub di sistema (`flathub`).
`remove` rimuove l'applicazione di sistema. Per entrambi i comandi Flatpak
chiede conferma quando si procede con l'operazione. Con `--yes` salta la conferma.

`list` elenca le applicazioni installate in una tabella con le colonne
`ID`, `Nome`, `Versione` e `Origine`, separate da tabulazioni. Se manca la
versione, mostra `sconosciuta`. `search` passa `TEXT` a `flatpak search` e ne
stampa i risultati. La ricerca usa i remoti configurati, tra cui Flathub
nell'immagine Tumas OS.

`ID` può contenere al massimo 255 byte e deve avere almeno tre parti
separate da punti. Ogni parte inizia con una lettera ASCII o un trattino
basso e può contenere solo lettere e cifre ASCII, trattini bassi e trattini.
`tumas` rifiuta un identificativo non valido prima di chiamare Flatpak.
`TEXT` deve contenere da 1 a 100 caratteri e non può cominciare con un
trattino. Anche il testo viene controllato prima di chiamare Flatpak.

Flatpak gestisce i permessi tramite polkit. Gli utenti del gruppo `wheel`
in una sessione locale e attiva possono installare e rimuovere applicazioni
di sistema senza password. Gli altri utenti devono autenticarsi con la
password di amministratore. `tumas install` e `tumas remove` chiamano Flatpak
direttamente, senza passare da `tumasd` e senza usare `sudo` o `pkexec`.

Esempi con Calcolatrice di GNOME, disponibile su Flathub. Le due righe di
installazione sono alternative.

```sh
tumas install org.gnome.Calculator
tumas install org.gnome.Calculator --yes
tumas list
tumas search calcolatrice
tumas remove org.gnome.Calculator
```

`TUMAS_FLATPAK` può indicare un eseguibile alternativo solo nelle build con
`debug_assertions` attivo, come quelle di `cargo test`. Nell'immagine viene
ignorata.

### Programmi Windows

```text
tumas compat run FILE [ARGUMENTS...]
tumas compat status [--json]
tumas compat list [TEXT] [--json]
tumas compat dualboot [--json]
tumas compat vm [--json]
tumas compat add [COMPONENT...] [--accept-license] [--json]
```

`run` accetta file esistenti con estensione `.exe` o `.msi`, anche in
maiuscolo. Se Bottles (`com.usebottles.bottles`) è installato in Flatpak per
l'utente o per il sistema, `run` apre il file con Bottles. Altrimenti mostra
come installare Bottles e usa Wine di sistema. Per un `.msi` esegue
`wine msiexec /i FILE`. Se mancano sia Bottles sia Wine, il comando fallisce.
Gli argomenti aggiuntivi sono ammessi solo per i file `.exe` eseguiti con Wine.
Al primo avvio Bottles mostra la propria guida e il programma richiesto
può non partire. Completa la guida e ripeti `tumas compat run FILE`.

`status` mostra la versione di Wine di sistema e indica se Bottles, Steam
(`com.valvesoftware.Steam`) e Heroic (`com.heroicgameslauncher.hgl`) sono
installati in Flatpak. Mostra anche `NTSYNC: attivo` o `NTSYNC: non attivo`,
`DXVK: attivo` o `DXVK: non attivo`, `VKD3D-Proton: attivo` o
`VKD3D-Proton: non attivo` e `GameMode: attivo` o `GameMode: non attivo`.
DXVK e VKD3D-Proton sono attivi quando il collegamento in `/etc/alternatives`
punta esattamente alla DLL prevista e quella DLL esiste. `--json` stampa lo
stesso riepilogo con le chiavi booleane `ntsync`, `dxvk`, `vkd3d_proton` e
`gamemode` per questi quattro controlli. I programmi a 32 bit usano sempre le
DLL DirectX di Wine; Bottles, Steam e Heroic usano le proprie copie.

`compat list` mostra tutte le voci se ometti `TEXT`. Con `TEXT` cerca nel nome
senza distinguere maiuscole e minuscole. Per ogni voce mostra nome, stato,
via, nota se presente e un collegamento alla ricerca su ProtonDB. Con
`--json` stampa un array con i campi `nome`, `stato`, `via`, `nota` e
`protondb`. `nota` vale `null` se manca o è vuota. Il comando legge il file
locale e funziona senza rete.

I nomi e le note di `programmi.toml` sono riportati nella lingua del file.
Nel riepilogo testuale si traducono le etichette e i valori enumerati, per
esempio `funziona` diventa `works`, `parziale` diventa `partial`,
`non funziona` diventa `does not work` e `nessuna` diventa `none`.

Il file è `crates/tumas/dati/compat/programmi.toml` nel repository e
`/usr/share/tumas/compat/programmi.toml` nell'immagine. La lista iniziale
contiene sei voci: Adobe Creative Cloud, Microsoft Office recente,
giochi con anti-cheat a livello di kernel, driver per Windows, alcuni sistemi
anticopia e Notepad++. La comunità amplia l'elenco. Per proporre una voce,
modifica il file nel repository e apri una pull request.

`tumas compat add` elenca i componenti disponibili. Con `--json` stampa
`destinazione` (`WINEPREFIX` se impostata e non vuota, altrimenti `~/.wine`)
e l'array `componenti`. Ogni voce contiene `nome`, `titolo`, `scopo`,
`dimensione_mb` (dimensione indicativa), `licenza` (URL) e `nota` (`null` se
assente). Lo scopo e la nota seguono la lingua del sistema. Usa `--json`
da sola per ottenere l'elenco anche senza Wine e senza rete.

Con `vcredist` e `dotnet`, `tumas compat add`
scarica da Microsoft Visual C++ v14 Redistributable e .NET Desktop Runtime 10
nelle versioni x64 e x86. Mostra le licenze Microsoft e chiede conferma prima
di scaricare. Con `--accept-license` basta il riepilogo. Controlla tutte le
impronte prima di installare come utente normale nel prefisso di Wine di
sistema (`WINEPREFIX` se impostata e non vuota, altrimenti `~/.wine`). Il
codice 102 indica che c'è già una versione più recente e l'installazione
prosegue. Il comando imposta Wine per preferire le librerie di Microsoft e
fa usare a .NET le funzioni di Windows. Se manca una sostituzione per Arial,
imposta Liberation Sans. Chiudi e riapri i programmi Windows già aperti.
Non serve riavviare il PC.
Tumas OS non distribuisce questi componenti. Per altri componenti, come
DirectX 9 o i font, puoi usare `winetricks`, che scarica anche da siti di terze
parti.

`dualboot` è un controllo in sola lettura. Non richiede privilegi, non monta
partizioni, non usa la rete e non modifica il sistema. Esegue
`lsblk -J -b -o NAME,PATH,SIZE,FSTYPE,PARTTYPE,LABEL,MOUNTPOINTS`.
Mostra `Windows: rilevato` se trova una partizione riservata Microsoft con
`PARTTYPE` uguale a `E3C9E316-0B5C-4DB8-817D-F92DF00215AE` (maiuscole e
minuscole equivalenti), una partizione BitLocker o una partizione di
ripristino di Windows. Le partizioni di ripristino hanno `PARTTYPE`
`DE94BBA4-06D1-4D40-A16A-BFD50179D6AC`, confrontato senza distinzione tra
maiuscole e minuscole. Sono escluse dagli elenchi NTFS e BitLocker. La sola
presenza di normali partizioni NTFS lascia lo stato a `Windows: non rilevato`.

Per ogni partizione NTFS mostra il percorso, l'etichetta (o `senza etichetta`),
la dimensione leggibile e il primo punto di montaggio disponibile, oppure
`non montata`. Per ogni partizione BitLocker mostra percorso e dimensione.
Se ne trova, ricorda che si sbloccano in Dolphin con la password o la chiave
di ripristino.

Il comando legge `timedatectl show -p LocalRTC --value`. Con `yes` mostra
`Orologio: ora locale`, con `no` mostra `Orologio: UTC`. Se rileva Windows e
l'orologio è in UTC, suggerisce di usare l'ora locale anche in Tumas OS.
Se trova partizioni NTFS, suggerisce di disattivare l'Avvio rapido di Windows.

Con `--json` stampa un oggetto con `windows` e `orologio_locale` booleani
(`true` per Windows rilevato e per l'ora locale) e con gli array `ntfs` e
`bitlocker`. Un array vuoto indica che il controllo non ha trovato partizioni
di quel tipo. Ogni voce NTFS contiene `percorso`, `etichetta`, `dimensione`
e `montaggio`. `etichetta` vale `null` se è assente o vuota e `montaggio`
vale `null` se la partizione non è montata. Ogni voce BitLocker contiene
`percorso` e `dimensione`.

Se `lsblk` manca, fallisce o produce un risultato non valido, le voci
`Windows`, `NTFS` e `BitLocker` risultano `sconosciuto` nel testo. Le chiavi
`windows`, `ntfs` e `bitlocker` valgono `null` nel JSON. Se lo stesso accade
con `timedatectl`, `Orologio` risulta `sconosciuto` e `orologio_locale` vale
`null`. In entrambi i formati il comando spiega il motivo sullo standard
error, conserva il risultato dell'altro controllo se disponibile ed esce con
codice 0.

L'immagine non include Bottles, Steam o Heroic. Puoi installarli da Flathub con
`tumas install` seguito dal relativo ID.

`TUMAS_FLATPAK`, `TUMAS_WINE`, `TUMAS_LSBLK` e `TUMAS_TIMEDATECTL` possono
indicare eseguibili alternativi per `flatpak`, `wine`, `lsblk` e `timedatectl`,
rispettivamente.
`TUMAS_RADICE` sostituisce la radice dei percorsi che `compat` controlla per
NTSYNC, per i collegamenti e le DLL di DXVK e VKD3D-Proton, per GameMode e per
il file della lista. Queste variabili valgono solo
nelle build con `debug_assertions` attivo, come quelle di `cargo test`.
Nell'immagine sono ignorate.

Per verificare se il sistema è pronto a eseguire Windows in una macchina
virtuale, usa uno dei seguenti comandi.

```text
tumas compat vm
tumas compat vm --json
```

Il comando opera in sola lettura, senza privilegi e senza rete. Non monta
nulla e non usa `sudo`, `pkexec`, D-Bus o `tumasd`. Esce con codice 0 anche
se qualche requisito manca o un controllo restituisce un dato sconosciuto.
Il codice 1 è riservato agli errori del comando.

Il riepilogo testuale mostra i risultati su righe distinte.

- **Virtualizzazione della CPU**. Cerca il token `vmx` o `svm` nelle righe
  `flags` di `/proc/cpuinfo`. Se non lo trova, consiglia di attivare VT-x o
  AMD-V nel BIOS o UEFI.
- **KVM**. Verifica che `/dev/kvm` sia presente e che l'utente possa aprirlo
  in lettura e scrittura.
- **RAM totale**. Legge `MemTotal` da `/proc/meminfo`. Sotto 8 GiB è
  `insufficiente`. Da 8 GiB inclusi a meno di 16 GiB è `sufficiente`, con la
  nota che la RAM basta appena. Da 16 GiB inclusi è `consigliata`.
- **Spazio libero**. Servono almeno 32 GiB nella cartella HOME.
- **Programmi**. Cerca nel `PATH` gli eseguibili `winboat`, `podman`,
  `podman-compose` e uno tra `xfreerdp` e `sdl-freerdp` per FreeRDP. Mostra una
  riga per ciascun programma.

L'ultima riga è `Pronto per Windows in macchina virtuale: si` se tutti i
requisiti sono soddisfatti, oppure `Pronto per Windows in macchina virtuale: no`
con l'elenco di quelli mancanti. Il testo riporta sempre
`Nota: Windows e la licenza non sono inclusi.` Chi usa la macchina virtuale
deve procurarsi l'immagine di Windows e la licenza.

Con `--json` il comando stampa un oggetto come questo.

```json
{
  "virtualizzazione": true,
  "kvm": true,
  "ram_byte": 17179869184,
  "ram_livello": "consigliata",
  "spazio_libero_byte": 34359738368,
  "programmi": {
    "winboat": false,
    "podman": true,
    "podman_compose": true,
    "freerdp": true
  },
  "pronto": false,
  "mancanti": ["winboat"]
}
```

`virtualizzazione` è un booleano o `null` se `/proc/cpuinfo` è illeggibile.
`kvm`, `pronto` e i quattro valori di `programmi` sono booleani. `ram_byte` e
`spazio_libero_byte` sono numeri di byte o `null` se il dato è indisponibile.
`ram_livello` vale `insufficiente`, `sufficiente`, `consigliata` o `null` se
il dato sulla RAM è indisponibile. `mancanti` è un array che può contenere
`virtualizzazione`, `kvm`, `ram`, `spazio`, `winboat`, `podman`,
`podman_compose` e `freerdp`. L'array è vuoto quando `pronto` vale `true`.

`TUMAS_RADICE` sostituisce la radice dei percorsi `/proc/cpuinfo`,
`/proc/meminfo` e `/dev/kvm`. `TUMAS_DF` indica un eseguibile alternativo a
`df` per il controllo dello spazio. Entrambe valgono solo nelle build con
`debug_assertions` attivo, come quelle di `cargo test`. Nell'immagine sono
ignorate.

### Migrazione da Windows

```text
tumas migrate find [--json]
tumas migrate copy --from PROFILE [--onedrive] [--folders LIST] [--dry-run] [--json]
tumas migrate copy --from PROFILE --folders documents,pictures --dry-run
```

`find` opera in sola lettura, come utente normale, senza montare partizioni
né usare la rete. Elenca i profili utente delle partizioni NTFS montate ed
esclude `Default`, `Default User`, `All Users`, `Public` e `defaultuser0`.
Per ogni profilo cerca `Desktop`, `Documents`, `Pictures`, `Music`, `Videos`
e `Downloads`. Se c'è `OneDrive`, cerca nell'ordine `OneDrive/Desktop` e
`OneDrive/Scrivania`, `OneDrive/Documents` e `OneDrive/Documenti`,
`OneDrive/Pictures` e `OneDrive/Immagini`. Se sono presenti entrambi i nomi
di una coppia, li elenca entrambi con la stessa etichetta. Per ogni cartella trovata mostra
il percorso, il numero di file e la dimensione, senza seguire collegamenti
simbolici. Il JSON esprime la dimensione in byte. Gli errori di lettura sono
contati e riportati.

Per le partizioni NTFS non montate, `find` suggerisce di aprirle in Dolphin o
di usare `udisksctl mount -b PERCORSO -o ro`. Elenca solo le partizioni BitLocker
ancora da sbloccare e suggerisce di sbloccarle in Dolphin con la password o la
chiave di ripristino.
Le partizioni di ripristino di Windows, con `PARTTYPE`
`DE94BBA4-06D1-4D40-A16A-BFD50179D6AC` (maiuscole e minuscole equivalenti),
sono escluse dagli elenchi NTFS e BitLocker sia da montate sia da non montate.

In `copy`, `--from` indica una cartella di profilo esistente (`.../Users/NOME`).
`--folders` seleziona le cartelle da copiare con un elenco separato da virgole.
Senza `--folders` il comando copia tutte le sei cartelle previste che trova
nel profilo. Le destinazioni si leggono con `xdg-user-dir`, con ripiego nelle
cartelle sotto `HOME` indicate nella tabella.

| Nome per `--folders` | Cartella nel profilo | Chiave XDG | Ripiego in `HOME` |
| --- | --- | --- | --- |
| `desktop` | `Desktop` | `DESKTOP` | `Scrivania` |
| `documents` | `Documents` | `DOCUMENTS` | `Documenti` |
| `pictures` | `Pictures` | `PICTURES` | `Immagini` |
| `music` | `Music` | `MUSIC` | `Musica` |
| `videos` | `Videos` | `VIDEOS` | `Video` |
| `downloads` | `Downloads` | `DOWNLOAD` | `Scaricati` |

`copy` rifiuta una destinazione dentro la sorgente. Unisce le cartelle,
copia solo file normali e cartelle e salta collegamenti simbolici, file
speciali, `desktop.ini` e `thumbs.db` (senza distinzione tra maiuscole e
minuscole). Conserva la data di modifica dei file copiati e salta i file già
presenti. Scrive ogni file in un temporaneo nella cartella di destinazione e
gli assegna il nome finale con un collegamento fisico. Se il collegamento
fisico non è supportato o è vietato, controlla di nuovo che il nome sia libero
e usa una rinomina. In questo caso una scrittura concorrente tra il controllo
e la rinomina può causare una sovrascrittura.

Prima di copiare i file, controlla lo spazio libero con
`df --output=avail -B1` e si ferma se lo spazio non basta. Gli errori sui
singoli file sono contati, la copia prosegue con gli altri file e il comando
esce con codice 1 in caso di errori. `--dry-run` non scrive nulla e riepiloga
quanti file e byte verrebbero copiati.

Il JSON di `find` contiene le seguenti chiavi.

- `profili`, con `nome`, `radice` e `cartelle`. Ogni cartella contiene `nome`,
  `percorso`, `file` e `byte`.
- `ntfs_non_montate`, con `percorso` ed `etichetta` per ciascuna partizione.
- `bitlocker`, con `percorso` per ciascuna partizione ancora da sbloccare.
- `errori`, con `percorso` e `messaggio` per ciascun errore di lettura.

Con `--json`, `copy` riporta `copiati`, `gia_presenti`, `saltati`, `errori`,
`byte`, `prova` e `onedrive_non_copiate`. In simulazione `copiati` e `byte`
indicano i file e i byte da copiare. `onedrive_non_copiate` è la lista dei
percorsi completi delle cartelle OneDrive segnalate a partire da `--from`.
I percorsi sono assoluti se lo è `--from`. La lista è vuota se non ci sono
cartelle da segnalare.
Solo con `--onedrive`, `onedrive_non_copiate` vale sempre `[]` e il JSON include
`onedrive_solo_cloud` e `onedrive_omonimi`, anche se vuote, con i percorsi
ordinati dei file di origine così come appaiono nel testo.

`TUMAS_LSBLK`, `TUMAS_XDG_USER_DIR` e `TUMAS_DF` possono indicare eseguibili
alternativi per `lsblk`, `xdg-user-dir` e `df`. Valgono solo nelle build con
`debug_assertions` attivo, come quelle di `cargo test`. L'immagine le ignora.

`copy` esclude le impostazioni di Windows e i programmi installati.
Senza `--onedrive` copia solo le sei cartelle elencate nella tabella. Se nel profilo c'è una
cartella `OneDrive` reale (non un collegamento simbolico) che contiene almeno
una cartella reale tra i sei nomi cercati da `find`, il riepilogo testuale
termina con un avviso anche con
`--dry-run`. Ecco il messaggio per `Desktop` e `Documents`.

```text
Attenzione: le cartelle di OneDrive non vengono copiate: OneDrive/Scrivania, OneDrive/Documenti
Copiale a mano con Dolphin da PERCORSO
```

`PERCORSO` è il percorso della cartella `OneDrive` nel profilo. Con
`--folders` l'avviso riguarda solo le cartelle scelte tra `desktop`,
`documents` e `pictures`. L'avviso è assente se scegli solo `music`,
`videos` o `downloads`, anche in combinazione tra loro.

L'avviso mostra ogni etichetta una sola volta, anche quando esistono entrambi
i nomi. `onedrive_non_copiate` contiene tutti i percorsi trovati, in ordine per
scrivania, documenti e immagini, con il nome inglese prima di quello italiano.

Con `--onedrive`, `copy` copia prima le cartelle locali selezionate e poi
Scrivania, Documenti e Immagini di OneDrive nelle stesse destinazioni XDG.
Rispetta `--folders`, unisce i nomi inglesi e italiani anche se manca la
cartella locale e rimuove l'avviso sulle cartelle da copiare a mano.

Un file OneDrive non vuoto che occupa zero blocchi e contiene solo zeri è
segnalato come «solo nel cloud». L'avviso invita ad aprirlo in Windows o a
scaricarlo dal sito di OneDrive. Un altro avviso elenca gli omonimi, cioè i
file OneDrive la cui destinazione è già prevista nello stesso giro oppure
contiene già un file normale di dimensione diversa. Un file esistente della
stessa dimensione conta come «Già presenti». I file solo nel cloud e gli
omonimi non vengono copiati, non occupano spazio nel calcolo e non sono
errori. Il testo li elenca in quest'ordine.

Le altre cartelle e OneDrive aziendale (per esempio `OneDrive - Azienda`)
sono esclusi. I file scaricati solo in parte non sono riconosciuti. Il
comportamento con un vero disco di Windows va provato su un PC reale.

### Diagnosi del PC

```text
tumas hardware [--json]
```

Il comando opera in sola lettura, come utente normale, senza usare la rete né
montare nulla. Non usa `sudo`, `pkexec`, D-Bus, `tumasd` né `dmidecode`.
Restituisce 0 anche se qualche dato è sconosciuto. Il codice 1 è riservato agli
errori che impediscono al comando di completarsi.

Il riepilogo testuale mostra una voce per riga.

- Sistema e versione da `/etc/os-release`, rispettivamente da `PRETTY_NAME` e
  `IMAGE_VERSION`, con `VERSION_ID` come ripiego per la versione.
- Kernel da `/proc/sys/kernel/osrelease`.
- Processore (`model name`) e numero di processori logici (voci `processor`)
  da `/proc/cpuinfo`.
- RAM totale da `MemTotal` in `/proc/meminfo`.
- Avvio `UEFI` se esiste `/sys/firmware/efi`, altrimenti `BIOS`.
- Secure Boot da `mokutil --sb-state`, con valore `attivo`, `spento` o
  `sconosciuto`.
- TPM `presente` se esiste `/sys/class/tpm/tpm0`, altrimenti `assente`.
- Macchina virtuale da `systemd-detect-virt`. Su un PC reale, `none` diventa
  `nessuna` e il codice di uscita 1 del rilevatore è normale. In una VM il
  riepilogo mostra il valore restituito dal rilevatore.
- Dispositivi PCI da `lspci -vmmnnk`, con tipo, nome, identificativo
  `vendor:device` e driver in uso (`nessuno` se manca). Sono incluse solo le
  schede grafiche (`0300`, `0302`, `0380`), la rete cablata (`0200`), il Wi-Fi
  (`0280`), l'audio (`0401`, `0403`) e i controller dei dischi (`0100`,
  `0104`, `0106`, `0108`). La classe `0100` comprende i controller SCSI
  e i dischi virtio delle macchine virtuali, entrambi mostrati come `Disco`.

Gli avvisi compaiono in fondo al riepilogo nei casi seguenti.

- Una scheda grafica, di rete o audio non ha un driver in uso.
- Una scheda NVIDIA (`10de`) usa `nouveau`. La scheda funziona con il driver
  libero e la variante NVIDIA non è ancora disponibile.
- È presente un controller dei dischi in modalità RAID (`0104`). Se Windows
  usa Intel RST o VMD, l'installatore potrebbe non vedere il disco.
- Secure Boot è spento.
- L'avvio è in modalità BIOS.
- Quando `systemd-detect-virt` restituisce `qemu`, cioè una macchina virtuale
  in emulazione software senza accelerazione hardware, l'avviso seguente
  compare per ultimo. Con `kvm`, `vmware`, `microsoft`, `oracle`, `apple`,
  `none` o valori sconosciuti l'avviso non compare.

  ```text
  Macchina virtuale emulata senza accelerazione hardware: il sistema è lento. Attiva l'accelerazione (KVM, WHPX o Hypervisor.framework) o, se il processore è diverso, usa una scheda video virtio con OpenGL (VirGL).
  ```

Con `--json` il comando scrive un oggetto JSON sullo standard output, come
nell'esempio seguente. Gli errori di rilevamento sono segnalati sullo standard
error.

```json
{
  "sistema": "Tumas OS",
  "versione": "1.0",
  "kernel": "6.12.0",
  "processore": "AMD Ryzen 5 5600G with Radeon Graphics",
  "processori_logici": 12,
  "ram_byte": 17179869184,
  "uefi": true,
  "secure_boot": "spento",
  "tpm": true,
  "virtuale": "none",
  "dispositivi": [
    {
      "tipo": "Rete cablata",
      "nome": "Realtek Semiconductor Co., Ltd. RTL8111/8168/8211/8411 PCI Express Gigabit Ethernet Controller",
      "pci": "10ec:8168",
      "driver": "r8169"
    }
  ],
  "avvisi": ["Secure Boot è spento."]
}
```

- `sistema`, `versione`, `kernel` e `processore` sono stringhe o `null`.
- `processori_logici` e `ram_byte` sono numeri interi o `null`. `ram_byte`
  esprime il totale in byte.
- `uefi` e `tpm` sono booleani. `secure_boot` è una stringa con valore
  `attivo`, `spento` o `sconosciuto`.
- `virtuale` è una stringa (`none` su un PC reale) o `null`.
- `dispositivi` è `null` se `lspci` manca o fallisce. Quando `lspci` riesce,
  è un array di oggetti con le stringhe `tipo`, `nome`, `pci` e `driver`.
  L'array è vuoto se non ci sono dispositivi delle classi elencate sopra.
- `avvisi` è un array di stringhe, vuoto quando non ci sono avvisi.

Il comando non raccoglie né stampa numeri di serie, indirizzi MAC, nome del
PC, nome utente, UUID dei dischi o percorsi della home. Non legge
`/etc/hostname`, `/sys/class/net` né `/etc/machine-id`.

`TUMAS_RADICE` sostituisce la radice dei percorsi letti. `TUMAS_LSPCI`,
`TUMAS_MOKUTIL` e `TUMAS_SYSTEMD_DETECT_VIRT` indicano eseguibili alternativi
per `lspci`, `mokutil` e `systemd-detect-virt`. Queste variabili valgono solo
nelle build con `debug_assertions` attivo, come quelle di `cargo test`.
L'immagine le ignora.

### Codec H.264

```text
tumas codec
tumas codec status [--json]
tumas codec enable
tumas codec disable
tumas codec license
```

Senza sottocomando, `tumas codec` si comporta come `status`. Il comando mostra
se il codec H.264 (OpenH264 di Cisco) è attivo, disattivato o da scaricare, la
versione del componente se disponibile e la riga di attribuzione richiesta
dalla licenza di Cisco:

```text
OpenH264 Video Codec provided by Cisco Systems, Inc.
```

Con `--json`, `status` restituisce un oggetto con `stato` (`attivo`,
`disattivato` o `da-scaricare`), `versione` (stringa o `null` se assente o
vuota) e `attribuzione` (la riga di Cisco).

Se il codec è attivo, il riepilogo indica `tumas codec disable` per
disattivarlo; se è disattivato, indica `tumas codec enable` per attivarlo. Se è
da scaricare, si scarica da solo appena c'è la rete, oppure subito con
`tumas codec enable`.

`enable` e `disable` chiedono l'autorizzazione di amministratore con polkit e
`pkexec`. Prima di attivare, `enable` stampa la riga di Cisco. Dopo
l'attivazione riavvia il browser e i programmi video aperti. Se
l'autorizzazione non viene concessa, il comando lo dice ed esce con un codice
diverso da 0.

`license` stampa il testo prodotto dal componente di sistema, senza
modificarlo.

Se il componente manca, il comando lo segnala e invita a eseguire
`tumas update`.

`TUMAS_OPENH264` e `TUMAS_PKEXEC` possono indicare eseguibili alternativi per
il componente del codec e per `pkexec`. Valgono solo nelle build con
`debug_assertions` attivo, come quelle di `cargo test`. Nell'immagine sono
ignorate.

### Librerie su richiesta

```sh
tumas libs
tumas libs list [--json]
tumas libs install compat java
tumas libs remove java
```

`tumas libs` e `tumas libs list` mostrano i gruppi disponibili e il loro
stato. Con `install` e `remove` puoi indicare uno o più nomi della tabella.
In `tumas libs install gtk2`, `gtk2` è il nome del gruppo. Il comando
accetta solo i gruppi elencati qui.

Con `--json`, `list` restituisce un array con un oggetto per gruppo.
Ogni oggetto contiene `nome`, `descrizione` nella lingua del comando,
`dimensione_mb` (intero o `null`), `stato` (`installato`, `pronto`,
`tolto`, `non-installato` o `parziale`) e `pacchetti` (array di nomi).

Per l'installazione serve una connessione a Internet. I pacchetti vengono
dai repository di Fedora. Installazione e rimozione richiedono
l'autorizzazione di un amministratore e diventano effettive dopo il riavvio.

| Gruppo | A cosa serve | Su disco |
| --- | --- | --- |
| `compat` | AppImage e programmi Linux meno recenti | |
| `python` | Strumenti per installare programmi Python | |
| `java` | Java 25 | |
| `dotnet` | .NET 10 per programmi Linux | circa 80 MB |
| `opencl` | Calcolo sulla scheda grafica con OpenCL | circa 270 MB |
| `gtk2` | Programmi GTK 2 | |
| `qt5` | Programmi Qt 5 | circa 180 MB |
| `windows` | Componenti aggiuntivi per programmi Windows | |

La parte principale di Java è già nell'immagine, perciò il gruppo
`java` occupa poco spazio.

Chi ha installato `compat` con una versione precedente lo vede «installato in
parte». Ripeti `tumas libs install compat` e riavvia. Dopo il comando e fino al
riavvio, lo stato è «pronto, serve un riavvio».

### Report per l'assistenza

`tumas report [--output FILE]` scrive un rapporto locale in
`$HOME/tumas-report-AAAAMMGG-HHMMSS.txt` oppure nel percorso indicato.
Il file ha permessi `0600`. Il comando rifiuta file esistenti e collegamenti
simbolici, anche pendenti. Funziona senza rete e non invia nulla.

Il rapporto contiene, in ordine, versione, stato dell'immagine, hardware,
codec H.264, spazio su disco, servizi falliti di sistema, servizi falliti
dell'utente, arresti anomali, errori dell'avvio attuale e del precedente.

Il comando oscura nomi utente e nomi completi, nome del PC, nomi delle reti
Wi-Fi e VPN, IP, MAC, email, credenziali e identificativo della macchina.
Se `nmcli` è indisponibile, il rapporto segnala che manca l'oscuramento dei
nomi delle reti. L'oscuramento automatico può avere lacune. Rileggi il
rapporto prima di condividerlo.

`TUMAS_DATE`, `TUMAS_DF`, `TUMAS_SYSTEMCTL`, `TUMAS_COREDUMPCTL`,
`TUMAS_JOURNALCTL` e `TUMAS_NMCLI` selezionano eseguibili alternativi
nelle build con `debug_assertions` attivo.

## Servizio tumasd

Il binario `/usr/libexec/tumasd` gira come root. Systemd lo avvia su richiesta
tramite l'attivazione D-Bus. Sul bus di sistema il nome e l'interfaccia sono
`net.tumas.Tumasd1` e l'oggetto è `/net/tumas/Tumasd1`.

I metodi `Aggiorna`, `TornaIndietro`, `ImpostaTemaAvvio`, `InstallaLibrerie`
e `RimuoviLibrerie` richiedono
un'operazione. Il servizio ne gestisce una alla volta e comunica l'esito con
il segnale `OperazioneFinita(id, operazione, riuscita, messaggio)`. Il metodo
`OperazioneInCorso` restituisce il nome dell'operazione corrente o una stringa
vuota.

Per `Aggiorna`, dopo l'autorizzazione il servizio legge `bootc status --json`.
Se ci sono pacchetti aggiunti nella versione avviata o in quella in attesa,
usa `rpm-ostree upgrade` e li conserva. Se i pacchetti di Fedora sono più
avanti dell'immagine, l'aggiornamento può fallire e il sistema resta com'è.
Il servizio usa `rpm-ostree upgrade` anche per conservare una modifica già in
attesa del riavvio, come un tema di avvio appena scelto.
Negli altri casi usa `bootc upgrade` e, se lo stato è illeggibile, ne scrive la
causa nel registro di sistema.

Polkit verifica l'azione associata a ciascun metodo che richiede un'operazione.

| Metodo | Azione polkit |
| --- | --- |
| `Aggiorna` | `net.tumas.tumasd.aggiorna` |
| `TornaIndietro` | `net.tumas.tumasd.torna-indietro` |
| `ImpostaTemaAvvio` | `net.tumas.tumasd.tema-avvio` |
| `InstallaLibrerie` | `net.tumas.tumasd.librerie` |
| `RimuoviLibrerie` | `net.tumas.tumasd.librerie` |

Le quattro azioni usano `auth_admin_keep` nella sessione attiva. L'autorizzazione
temporanea vale per il processo che la richiede. Poiché `tumas` è un comando
breve, polkit può chiedere di nuovo la password a ogni invocazione. Negli altri
casi le quattro azioni usano `auth_admin`.

L'immagine installa questi file per il servizio.

- Unità systemd in `/usr/lib/systemd/system/tumasd.service`
- Attivazione D-Bus in `/usr/share/dbus-1/system-services/net.tumas.Tumasd1.service`
- Politica del bus in `/usr/share/dbus-1/system.d/net.tumas.Tumasd1.conf`
- Politica polkit in `/usr/share/polkit-1/actions/net.tumas.tumasd.policy`

L'unità limita il servizio con `NoNewPrivileges`, `LockPersonality`,
`RestrictRealtime`, `SystemCallArchitectures`, `ProtectHostname`,
`ProtectClock` e `UMask`. Per consentire al servizio di avviare `bootc` e
`rpm-ostree`, l'unità omette `ProtectSystem=strict`, `PrivateTmp` e i
filtri delle chiamate di sistema.

## Tumas Center

Tumas Center è l'app grafica di Tumas OS. La pagina Sistema mostra lo stato
dell'immagine avviata. In Aspetto puoi cambiare la palette e il tema di
avvio. In Aggiornamenti puoi preparare un aggiornamento o il ritorno alla
versione precedente. La pagina Applicazioni elenca, cerca, installa e
rimuove applicazioni Flatpak.
La pagina Programmi Windows mostra cosa è pronto sul PC, permette di cercare
i programmi conosciuti e verificarne la compatibilità e, dopo una conferma,
di installare Bottles, Steam e Heroic. Permette anche di installare i componenti
di Microsoft per Wine dopo avere accettato la licenza. Lo stato del dual boot e
quello della macchina virtuale sono mostrati a solo scopo informativo.
La pagina Librerie e codec permette di installare o rimuovere gruppi di
librerie aggiuntive e di attivare o disattivare il codec H.264.
La pagina Questo PC mostra i dati del computer e permette di creare un
rapporto per l'assistenza.
La pagina Migra da Windows trova i profili sui dischi montati, simula la
migrazione e copia le cartelle scelte dopo una conferma.
Se provi a chiudere la finestra durante un'operazione, l'app chiede conferma.

L'app non usa D-Bus direttamente e gira senza privilegi. Esegue il comando
`tumas` passando una lista di argomenti. Per le operazioni di sistema
`tumasd` e polkit gestiscono le autorizzazioni. Per Flatpak le gestisce
polkit. Quando serve, polkit mostra la richiesta della password.

`TUMAS_COMANDO` può indicare il percorso di un eseguibile alternativo solo
nelle build CMake con `BUILD_TESTING` attivo. L'immagine usa
`-DBUILD_TESTING=OFF` e ignora la variabile. Se la variabile manca o è vuota,
l'app usa `tumas`.

L'app usa C++17, QML e Kirigami. Si compila con CMake e Ninja. È separata
dal workspace Cargo e non aggiunge dipendenze Rust.
Su Fedora servono `gcc-c++`, `cmake`, `ninja-build`, `qt6-qtbase-devel`,
`qt6-qtdeclarative-devel`, `kf6-kirigami`, `kf6-kirigami-devel` ed
`extra-cmake-modules`.

Dalla radice del repository esegui questi comandi.

```sh
cmake -S center -B build -G Ninja
cmake --build build --parallel
ctest --test-dir build --output-on-failure
```

## Tumas Benvenuto

Tumas Benvenuto è la procedura guidata del primo accesso dopo Plasma Setup.
Puoi scegliere una palette, installare le app consigliate e aprire Tumas Center
dalla pagina finale.

L'app gira senza privilegi. Esegue `tumas` passando una lista di argomenti.
`TUMAS_COMANDO` può indicare un eseguibile alternativo solo nelle build CMake
con `BUILD_TESTING` attivo. L'immagine usa `-DBUILD_TESTING=OFF` e ignora
la variabile. Polkit gestisce le autorizzazioni per Flatpak.

Quando premi «Inizia», l'app salva il file `~/.config/tumas/benvenuto-fatto`
e si chiude. Se `XDG_CONFIG_HOME` è impostata, usa
`$XDG_CONFIG_HOME/tumas/benvenuto-fatto`. L'avvio automatico parte a ogni
accesso a Plasma e l'app esce subito se trova il file. La voce di menu
«Benvenuto in Tumas OS» usa `--sempre` per riaprire la procedura anche se
è già stata completata. Con `USER=plasma-setup` l'app esce subito anche con
`--sempre`.

CMake installa `tumas-benvenuto` in `bin` e la voce di menu
`net.tumas.Benvenuto.desktop` in `share/applications`. Installa il file per
l'avvio automatico con lo stesso nome in `etc/xdg/autostart` sotto il prefisso
di prova. Se configuri CMake con `-DCMAKE_INSTALL_PREFIX=/usr`, la cartella
è `/etc/xdg/autostart`.

Le dipendenze su Fedora sono le stesse di Tumas Center. Tumas Benvenuto è
separato dal workspace Cargo e non aggiunge dipendenze Rust. Dalla radice del
repository si compila e si testa con gli stessi comandi di Tumas Center.

```sh
cmake -S center -B build -G Ninja
cmake --build build --parallel
ctest --test-dir build --output-on-failure
```

## Compilazione e test

Il progetto usa Rust 1.100, edition 2024. Dalla radice del repository, con
`rustfmt` e `clippy` disponibili, esegui questi comandi.

```sh
cargo build --release --locked
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

`cargo build --release --locked` produce `target/release/tumas` e
`target/release/tumasd`. La CI esegue i controlli di formattazione, Clippy e i
test per entrambi i crate del workspace. Controlla anche le dipendenze del
workspace con il comando seguente.

```sh
cargo deny check
```

Le [prove manuali in una VM Tumas OS](docs/DA-PROVARE.md) coprono anche
l'integrazione con Plasma e `rpm-ostree`.

## Librerie

Le sole librerie ammesse come dipendenze dirette sono `clap` e `serde`
(entrambe con `derive`), `serde_json`, `toml`, `anyhow` e `zbus` versione 5.
Sono ammesse anche le dipendenze transitive di `zbus`. Ogni nuova libreria va
approvata prima di essere aggiunta. `Cargo.lock` va committato. I test usano
solo la libreria standard e i file di prova nel repository.

## Licenza

Il codice di questo repository è distribuito con la GNU General Public License
versione 3 (GPL-3.0). Il testo completo della licenza è nel file [LICENSE](LICENSE).

Loghi e marchi Tumas non sono coperti dalla licenza.
