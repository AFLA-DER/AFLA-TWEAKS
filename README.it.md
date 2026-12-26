<p align="center">
  <img src="assets/icons/flag-gb.svg" height="14" alt=""> <a href="README.md">English</a> · <img src="assets/icons/flag-it.svg" height="14" alt=""> <b>Italiano</b>
</p>

<p align="center">
  <img src="../../raw/stats/banner.png" width="100%" alt="AFLA TWEAKS: monitora, pulisci e ottimizza Windows 11. Gratuito, open source, funziona offline. Statistiche del progetto: download totali e stelle su GitHub, aggiornate ogni giorno.">
</p>

<p align="center">
  <a href="../../releases/latest"><img src="assets/readme/it-download.png" width="300" alt="Scarica AFLA TWEAKS per Windows 11"></a>
</p>

<p align="center">
  <a href="#base-o-pro">Base o Pro</a> ·
  <a href="#installare">Installare</a> ·
  <a href="#aiuto-e-sostegno">Aiuto e sostegno</a>
</p>

AFLA TWEAKS è un'app per Windows 11 che ti mostra cosa sta facendo il PC, libera spazio e applica ottimizzazioni che annulli con un clic. Funziona offline e non chiede account; non manda dati d'uso e va su internet solo dopo che hai detto sì.

> [!NOTE]
> **Alpha.** In modalità Base AFLA TWEAKS cambia solo ciò che Windows lascia cambiare al tuo account senza amministratore: le tue impostazioni e i piani di energia, che sono gli stessi per tutto il PC. Dalla 0.2.0 la modalità Pro può cambiare anche impostazioni di sistema con l'amministratore: le modifiche le fa un processo a parte, mai la finestra. Prima di ognuna l'app salva i valori originali in un kit d'emergenza, e alla prima della giornata crea un punto di ripristino se la Protezione sistema è accesa. Dalla 0.3.0 Pro può anche cambiare servizi, attività pianificate e DNS, svuotare i registri eventi, avviare riparazioni e installare driver. Dalla 0.4.0 può copiare i driver e rimetterli, e leggere la temperatura di ogni core con PawnIO, un driver a parte che si installa solo dopo un sì. Dalla 0.5.0 può regolare molti servizi insieme partendo da quello che usi, installare distribuzioni Linux con i comandi di Microsoft, cambiare le impostazioni dentro alcuni mouse e tastiere e ripetere macro da tastiera. Le [note della 0.5.0](docs/release-notes/0.5.0.md) elencano le novità e che cosa non è ancora stato provato.

<p align="center">
  <img src="assets/readme/it-home.png" width="100%" alt="La Home in modalità Pro: tweak attivi (34 su 39), download, una notifica di poco spazio libero, il saluto, la casella di ricerca e tre consigli con il loro pulsante.">
</p>

## Base o Pro

Scegli la modalità la prima volta che apri l'app, e la cambi quando vuoi in Impostazioni › Aspetto.

**Base** è pensata per chi inizia: pagine semplici, ogni opzione spiegata con parole chiare. **Pro** è per gli esperti e mostra ogni dettaglio tecnico, come la chiave e il valore di registro sotto ogni tweak, e quattro pagine in più: Servizi, Attività pianificate, Linux e Log.

<p align="center">
  <img src="assets/readme/it-base-vs-pro.svg" width="100%" alt="La pagina Tweak in modalità Base e in modalità Pro, con un divisore che scorre tra le due. Pro mostra più tweak e il valore di registro sotto ognuno.">
</p>

<details>
<summary>Le due modalità affiancate, senza animazione</summary>
<br>
<table>
  <tr>
    <td width="50%"><img src="assets/readme/it-base.png" alt="Modalità Base, per chi inizia: la pagina Tweak con una breve spiegazione sotto ogni tweak."><br><b>Base</b>, per chi inizia</td>
    <td width="50%"><img src="assets/readme/it-pro.png" alt="Modalità Pro, per gli esperti: la stessa pagina con chiave e valore di registro sotto ogni tweak."><br><b>Pro</b>, per gli esperti</td>
  </tr>
</table>
</details>

## Installare

Serve Windows 11 x64, build 26100 o successiva, con processore AMD o Intel.

1. Scarica `AFLA-TWEAKS-0.5.0-setup.exe` dalla pagina [Releases](../../releases/latest).
2. Controlla che la sua impronta SHA-256 coincida con quella scritta nella release:

   ```powershell
   Get-FileHash .\AFLA-TWEAKS-0.5.0-setup.exe -Algorithm SHA256
   ```

3. Apri il file. Non è ancora firmato, quindi Windows SmartScreen può mostrare "Windows ha protetto il PC": scegli "Ulteriori informazioni" e poi "Esegui comunque", ma solo se l'impronta coincideva.
4. Leggi l'avviso legale, scegli la cartella (quella proposta è `%LOCALAPPDATA%\Programs\AFLA TWEAKS`) e premi Installa.

Dalla 0.4.0 in poi l'app si aggiorna da sola: scarica la versione nuova, la controlla e mostra **Riavvia per aggiornare**. Le versioni precedenti si aggiornano a mano: apri il file nuovo e premi Aggiorna. Impostazioni, profilo e backup restano. Per disinstallare vai in Impostazioni di Windows › App › App installate › AFLA TWEAKS.

## Se Windows non si avvia

In Base le ottimizzazioni cambiano solo impostazioni del tuo account. Quelle con amministratore, in Pro, cambiano impostazioni di sistema, e i loro valori originali restano in `C:\AFLA TWEAKS Ripristino`. Se Windows non parte, per qualunque motivo, prova in quest'ordine:

1. Dopo due avvii falliti Windows apre da solo l'Ambiente ripristino Windows. Ci arrivi anche tenendo premuto Maiusc mentre scegli Riavvia.
2. Se hai usato ottimizzazioni di Pro, scegli Risoluzione dei problemi › Opzioni avanzate › Prompt dei comandi e lancia `ripristina.cmd` dalla cartella `AFLA TWEAKS Ripristino` (lì la lettera del disco può non essere C:):
   1. Se il disco è protetto da BitLocker, Windows chiede la chiave di ripristino (vedi il punto 4).
   2. Cerca la cartella con `dir "C:\AFLA TWEAKS Ripristino"`. Se non c'è, prova D:, E: e così via.
   3. Lancia lo script con la lettera trovata, per esempio `"D:\AFLA TWEAKS Ripristino\ripristina.cmd"`.
   4. Lo script dice cosa ha fatto e lo scrive in `ripristina.log`. Chiudi il Prompt dei comandi e scegli Continua per avviare Windows.

   Le stesse istruzioni sono nel file LEGGIMI.txt della cartella.
3. Altrimenti, o se non è bastato, scegli Risoluzione dei problemi › Opzioni avanzate › Ripristino configurazione di sistema, e un punto di ripristino di prima del problema; quelli di AFLA TWEAKS si chiamano "AFLA TWEAKS - prima di …".
4. Se il PC chiede la chiave di ripristino di BitLocker, la trovi da un altro dispositivo su [aka.ms/myrecoverykey](https://aka.ms/myrecoverykey), con il tuo account Microsoft.
5. Come ultima strada: Risoluzione dei problemi › Reimposta il PC › Mantieni i miei file. I programmi andranno reinstallati.

## Aiuto e sostegno

Domande, problemi e idee si portano sul server Discord. AFLA TWEAKS è gratuito: se ti è utile, con Ko-fi lo aiuti ad andare avanti.

<p align="center">
  <a href="https://discord.gg/q7MpSYSnTU"><img src="assets/readme/it-discord.png" width="410" alt="Serve una mano? Chiedi pure sul server Discord di AFLA TWEAKS."></a>
  <a href="https://ko-fi.com/aflatweaks"><img src="assets/readme/it-kofi.png" width="410" alt="Sostieni AFLA TWEAKS su Ko-fi."></a>
</p>

## Compilare dal sorgente

Servono [Rust](https://rustup.rs/) e Visual Studio Build Tools con il carico di lavoro "Sviluppo di applicazioni desktop con C++" e Windows 11 SDK.

```powershell
cargo run -p afla-app
```

Così parte la versione di sviluppo, che si apre subito senza installarla. La versione release (`cargo run -p afla-app --release`), aperta da fuori della sua cartella di installazione, parte invece come installer.

Fatto con [Rust](https://www.rust-lang.org/) e [GPUI](https://www.gpui.rs/), il framework grafico dell'editor Zed, con i componenti di [gpui-kit](https://github.com/longbridge/gpui-component).

## Sviluppo assistito da AI

AFLA TWEAKS è sviluppato da **AFLA DER** con l'aiuto di **Claude (Anthropic)**, un assistente AI per la programmazione. L'AI ha aiutato a progettare l'architettura e a scrivere parte del codice; l'autore prova e approva ogni modifica e ne è responsabile.

## Licenza

Copyright (C) 2026 AFLA DER

AFLA TWEAKS è software libero, distribuito secondo i termini della **GNU General Public License v3.0 o successiva** (`GPL-3.0-or-later`); il testo completo è nel file [LICENSE](LICENSE).

Le librerie Rust, i caratteri (Archivo, JetBrains Mono e OpenDyslexic, SIL Open Font License, in `assets/fonts`) e le icone (Lucide, ISC; Simple Icons, CC0) hanno le loro licenze. L'elenco è in [crates/afla-app/licenses.txt](crates/afla-app/licenses.txt) e nell'app, in Impostazioni › Info › Licenze.

Il nome **"AFLA TWEAKS"** e il suo logo non sono coperti dalla licenza del codice: le versioni derivate devono usare un nome e un logo diversi.
