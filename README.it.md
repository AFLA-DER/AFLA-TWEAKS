<p align="center">
  <img src="assets/icons/flag-gb.svg" height="14" alt=""> <a href="README.md">English</a> · <img src="assets/icons/flag-it.svg" height="14" alt=""> <b>Italiano</b>
</p>

<p align="center">
  <img src="../../raw/stats/banner.png" width="100%" alt="AFLA TWEAKS: monitora, pulisci e ottimizza Windows 11. Gratuito, open source, senza account. Un grafico mostra giorno per giorno i download e le stelle su GitHub in totale.">
</p>

<p align="center">
  <a href="../../releases/download/v0.5.0/AFLA-TWEAKS-0.5.0-setup.exe"><img src="assets/readme/it-download.png" width="300" alt="Scarica AFLA TWEAKS per Windows 11"></a>
  <br>
  Il pulsante scarica l'ultima versione. <a href="../../releases">Tutte le versioni e le loro note</a>
</p>

<p align="center">
  <a href="#cosa-fa">Cosa fa</a> ·
  <a href="#installare">Installare</a> ·
  <a href="#sicurezza">Sicurezza</a> ·
  <a href="#domande">Domande</a> ·
  <a href="#sostieni-il-progetto">Sostieni il progetto</a>
</p>

<img src="assets/readme/name.svg" height="12" alt="AFLA TWEAKS"> è un'app gratuita per Windows 11: ti mostra cosa sta facendo il PC, libera spazio e applica tweak che annulli con lo stesso interruttore. Non c'è un account da creare e non raccoglie dati d'uso. Va su internet solo per quello che hai scelto o permesso, e l'elenco completo è in Impostazioni › Permessi.

> [!NOTE]
> **È un'alpha.** Alcune parti della 0.5.0 sono state provate su un solo PC, altre non ancora su un PC vero. Le [note di versione](docs/release-notes/0.5.0.md) dicono quali, alla voce "Da sapere".

https://github.com/user-attachments/assets/035252c3-75f3-49b0-b0fd-5467dd8091b0

<p align="center">
  <img src="assets/readme/it-home.webp" width="100%" alt="La Home: i download, una notifica di poco spazio libero, la casella di ricerca e i consigli, ognuno con il suo pulsante.">
</p>

## Cosa fa

- **Ti dice cosa conviene sistemare.** La Home ti dà al massimo tre consigli, e Monitor live misura processore, scheda video, memoria, dischi e rete, anche mentre giochi.
- **Alleggerisce Windows** con 100 tweak, tre piani per l'energia e il controllo dei programmi che partono con il PC.
- **Libera spazio**: fa pulizia, trova cosa riempie i dischi e disinstalla i programmi insieme alle tracce che lasciano.
- **Si occupa di programmi e driver.** Installa e aggiorna le app da un catalogo, e in Pro installa la versione del driver NVIDIA o AMD che scegli tu, anche una più vecchia.
- **Regola schermo, tastiera e mouse**: risoluzioni su misura, luce notturna, colori, cosa fa ogni tasto, DPI e batteria dei mouse supportati.
- **Aiuta quando qualcosa non va**, con il test dei dischi, un diario di cosa è cambiato sul PC, le riparazioni e i backup.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/it-monitor.webp" alt="Monitor live: uso, frequenza, temperatura e potenza del processore, e la memoria in uso."></td>
    <td width="50%"><img src="assets/readme/it-space.webp" alt="Pulizia: lo spazio che puoi liberare e le voci da scegliere."></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/it-devices.webp" alt="Mouse e Tastiera: cosa fa ogni pulsante del mouse, la sua batteria e i tasti disegnati sullo schermo."></td>
    <td width="50%"><img src="assets/readme/it-programs.webp" alt="Programmi: il catalogo delle app consigliate, divise per categoria."></td>
  </tr>
</table>

### Base o Pro

Scegli la prima volta che apri l'app, e puoi cambiare dopo in Impostazioni › Aspetto. Sono gratuite tutte e due.

**Base** ha pagine semplici e spiega ogni opzione con parole chiare. **Pro** mostra i dettagli tecnici, come il valore di registro sotto ogni tweak, e aggiunge cinque pagine: Servizi, Attività pianificate, Linux, Macro e Log.

<p align="center">
  <img src="assets/readme/it-base-vs-pro.svg" width="100%" alt="La pagina Tweak in modalità Base e in modalità Pro, con un divisore che scorre tra le due. Pro mostra più tweak e il valore di registro sotto ognuno.">
</p>

<details>
<summary>Le due modalità affiancate, senza animazione</summary>
<br>
<table>
  <tr>
    <td width="50%"><img src="assets/readme/it-base.png" alt="Modalità Base: la pagina Tweak con una breve spiegazione sotto ogni tweak."><br><b>Base</b></td>
    <td width="50%"><img src="assets/readme/it-pro.png" alt="Modalità Pro: la stessa pagina con chiave e valore di registro sotto ogni tweak."><br><b>Pro</b></td>
  </tr>
</table>
</details>

## Installare

Serve Windows 11 x64, build 26100 o successiva, con processore AMD o Intel.

1. **[Scarica AFLA-TWEAKS-0.5.0-setup.exe](../../releases/download/v0.5.0/AFLA-TWEAKS-0.5.0-setup.exe)**, sempre l'ultima versione. Quelle precedenti sono nella [pagina delle release](../../releases).
2. [Controlla il file](#controlla-il-file-scaricato): basta un comando.
3. Aprilo. Il file non è firmato, quindi Windows può mostrare "Windows ha protetto il PC": scegli "Ulteriori informazioni" e poi "Esegui comunque", ma solo se il controllo è andato bene.
4. Leggi l'avviso legale, scegli la cartella e premi Installa.

## Sicurezza

- **Base lavora con i permessi del tuo account:** cambia le tue impostazioni e i piani di energia del PC, e quando serve di più, come per togliere alcuni programmi, è Windows a chiedertelo. Pro può cambiare anche impostazioni di sistema, e lì il lavoro lo fa un processo a parte con i permessi di amministratore, mai la finestra.
- **Prima si salvano i valori originali.** A ogni modifica di sistema l'app li scrive in un kit d'emergenza, e alla prima della giornata crea un punto di ripristino se la Protezione sistema è accesa.
- **Se cambi un tasto o un pulsante, o usi la funzione Tasti opposti della pagina Tastiera, l'app deve vedere i tasti o i pulsanti che premi in ogni programma** per applicare la modifica. Non li salva e non li manda da nessuna parte. I tasti che registri in una macro restano in chiaro sul PC, quindi non registrare password.
- **PawnIO è un driver a parte.** Legge la temperatura di ogni core e il chip della RAM, solo in Pro e solo dopo il tuo sì.
- **Il file pubblicato lo costruisce GitHub** da questo codice pubblico, con [questi passaggi](.github/workflows/release.yml).

### Scansione di VirusTotal

<!-- PRIMA DI PUBBLICARE LA 0.5.0: scansionare AFLA-TWEAKS-0.5.0-setup.exe preso dalla bozza della release, poi sostituire immagine, versione, data, risultato, SHA-256 e link qui e in README.md, e togliere l'avviso. -->

> [!WARNING]
> **Segnaposto.** Questa è la scansione dell'ultima build di prova, fatta sul PC dello sviluppatore. Il file che scarichi qui lo costruisce GitHub e ha un altro SHA-256: al suo posto andrà la sua scansione.

<p align="center">
  <a href="https://www.virustotal.com/gui/file/d286f33f46eb90d080cbeb06485f51f1bfdbaf3a649120eb30bfdf357fa80be5"><img src="assets/readme/virustotal.png" width="700" alt="Rapporto di VirusTotal sull'ultima build di prova della versione 0.5.0: 0 segnalazioni su 67."></a>
</p>

| Versione | 0.5.0, ultima build di prova |
|---|---|
| **Data della scansione** | 29 dicembre 2026 |
| **Risultato** | 0 segnalazioni su 67 |
| **SHA-256** | `d286f33f46eb90d080cbeb06485f51f1bfdbaf3a649120eb30bfdf357fa80be5` |
| **Rapporto** | [Aprilo su VirusTotal](https://www.virustotal.com/gui/file/d286f33f46eb90d080cbeb06485f51f1bfdbaf3a649120eb30bfdf357fa80be5) |

Una scansione dice cosa hanno trovato quegli antivirus quel giorno. Non dimostra che un file sia sicuro, e una fatta più avanti può dare un risultato diverso.

### Controlla il file scaricato

Apri PowerShell e lancia questo comando, cambiando la cartella se hai salvato il file altrove:

```powershell
Get-FileHash "$env:USERPROFILE\Downloads\AFLA-TWEAKS-0.5.0-setup.exe" -Algorithm SHA256
```

Il codice lungo sotto "Hash" deve essere uguale allo SHA-256 in fondo all'[ultima release](../../releases/latest); le maiuscole non contano. Se è diverso, elimina il file e non aprirlo.

## Domande

<details>
<summary><b>Posso annullare quello che ho cambiato?</b></summary>
<br>

Un tweak torna com'era con lo stesso interruttore. Servizi, DNS e attività pianificate si annullano uno per uno dalla pagina Backup, dove trovi anche i backup dell'app.

</details>

<details>
<summary><b>Come si aggiorna?</b></summary>
<br>

Dalla 0.4.0 in poi l'app si aggiorna da sola: quando vedi **Riavvia per aggiornare**, basta un clic. Con una versione precedente scarica il file nuovo e installalo sopra quella che hai. Impostazioni, profilo e backup restano.

</details>

<details>
<summary><b>Come si disinstalla?</b></summary>
<br>

Da Impostazioni di Windows › App › App installate › AFLA TWEAKS.

</details>

<details>
<summary><b>Funziona con il mio mouse e la mia tastiera?</b></summary>
<br>

Cambiare cosa fa un tasto o un pulsante funziona con tutti. Le regolazioni salvate dentro il dispositivo chiedono un modello supportato: quattro mouse Attack Shark, molti Logitech e Razer, le tastiere compatibili con VIA e quelle dei portatili ASUS. Tra i mouse, solo l'Attack Shark R5 Ultra è stato provato davvero. Se il tuo manca, scrivici marca e modello su Discord.

</details>

<details>
<summary><b>Posso usare tasti cambiati e macro nei giochi online?</b></summary>
<br>

Alcuni giochi non ammettono i tasti cambiati o i Tasti opposti, e molti vietano le macro e possono bloccare l'account. Lì spegnili.

</details>

<a name="se-windows-non-si-avvia"></a>

<details>
<summary><b>E se Windows non si avvia?</b></summary>
<br>

Qualunque sia il motivo, prova in quest'ordine:

1. Dopo due avvii falliti Windows apre da solo il suo ambiente di ripristino. Ci arrivi anche tenendo premuto Maiusc mentre scegli Riavvia.
2. Se hai usato Pro, scegli Risoluzione dei problemi › Opzioni avanzate › Prompt dei comandi e rimetti i valori originali con il kit d'emergenza:
   1. Se BitLocker protegge il disco, Windows chiede la chiave di ripristino (vedi il punto 4).
   2. Cerca la cartella con `dir "C:\AFLA TWEAKS Ripristino"`. Lì la lettera del disco può essere diversa: se non c'è, prova D:, E: e così via.
   3. Lancia lo script con la lettera trovata, per esempio `"D:\AFLA TWEAKS Ripristino\ripristina.cmd"`.
   4. Lo script dice cosa ha fatto e lo scrive in `ripristina.log`. Chiudi il Prompt dei comandi e scegli Continua.

   Le stesse istruzioni sono nel file LEGGIMI.txt della cartella.
3. Se non è bastato, scegli Risoluzione dei problemi › Opzioni avanzate › Ripristino configurazione di sistema e un punto di prima del problema. Quelli dell'app si chiamano "AFLA TWEAKS - prima di …".
4. Se il PC chiede la chiave di BitLocker, la trovi da un altro dispositivo su [aka.ms/myrecoverykey](https://aka.ms/myrecoverykey), con il tuo account Microsoft.
5. Come ultima strada: Risoluzione dei problemi › Reimposta il PC › Mantieni i miei file. I programmi andranno reinstallati.

</details>

## Sostieni il progetto

Porta domande, problemi e idee sul server Discord. Se l'app ti è utile, con Ko-fi la aiuti ad andare avanti, e lo fa anche una stella su questa pagina.

<p align="center">
  <a href="https://discord.gg/q7MpSYSnTU"><img src="assets/readme/it-discord.png" width="410" alt="Serve una mano? Chiedi pure sul server Discord di AFLA TWEAKS."></a>
  <a href="https://ko-fi.com/aflatweaks"><img src="assets/readme/it-kofi.png" width="410" alt="Sostieni AFLA TWEAKS su Ko-fi."></a>
</p>

## Codice e licenza

<details>
<summary><b>Compilare dal sorgente</b></summary>
<br>

Servono [Rust](https://rustup.rs/) e Visual Studio Build Tools con il carico di lavoro "Sviluppo di applicazioni desktop con C++" e Windows 11 SDK.

```powershell
cargo run -p afla-app
```

Così parte la versione di sviluppo, senza installarla. La versione release (`cargo run -p afla-app --release`), aperta da fuori della sua cartella di installazione, parte come installer.

L'interfaccia usa [GPUI](https://www.gpui.rs/), il framework grafico dell'editor Zed, con i componenti di [gpui-kit](https://github.com/longbridge/gpui-component).

</details>

**AFLA DER** sviluppa l'app con l'aiuto di **Claude (Anthropic)**, un assistente AI che ha aiutato a progettare l'architettura e a scrivere parte del codice. L'autore prova e approva ogni modifica e ne è responsabile.

Copyright (C) 2026 AFLA DER. Il codice è software libero, con la **GNU General Public License v3.0 o successiva** ([LICENSE](LICENSE)). Librerie, caratteri e icone hanno [le loro licenze](crates/afla-app/licenses.txt). Il nome "AFLA TWEAKS" e il logo non sono coperti dalla licenza del codice: le versioni derivate devono usare un nome e un logo diversi.
