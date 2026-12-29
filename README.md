<p align="center">
  <img src="assets/icons/flag-gb.svg" height="14" alt=""> <b>English</b> · <img src="assets/icons/flag-it.svg" height="14" alt=""> <a href="README.it.md">Italiano</a>
</p>

<p align="center">
  <img src="../../raw/stats/banner.png" width="100%" alt="AFLA TWEAKS: monitor, clean and optimize Windows 11. Free, open source, no account. A chart shows the project's total downloads and GitHub stars day by day.">
</p>

<p align="center">
  <a href="../../releases/download/v0.5.0/AFLA-TWEAKS-0.5.0-setup.exe"><img src="assets/readme/en-download.png" width="300" alt="Download AFLA TWEAKS for Windows 11"></a>
  <br>
  The button downloads the latest version. <a href="../../releases">All versions and their notes</a>
</p>

<p align="center">
  <a href="#what-it-does">What it does</a> ·
  <a href="#install">Install</a> ·
  <a href="#security">Security</a> ·
  <a href="#questions">Questions</a> ·
  <a href="#support-the-project">Support the project</a>
</p>

<img src="assets/readme/name.svg" height="12" alt="AFLA TWEAKS"> is a free app for Windows 11: it shows what your PC is doing, frees space and applies tweaks you can undo with the same switch. There's no account to create and it collects no usage data. It goes online only for what you chose or allowed, and the full list is in Settings › Permissions.

> [!NOTE]
> **It's an alpha.** Some parts of 0.5.0 were tried on one PC only, and others not yet on a real one. The [release notes](docs/release-notes/0.5.0.md) say which, under "Good to know".

https://github.com/user-attachments/assets/34501e71-d8d4-4691-ab7d-361fb0866f06

## What it does

<p align="center">
  <img src="assets/readme/en-home.webp" width="100%" alt="The Home page: downloads, a notification about low disk space, the search box and the advice, each piece with its button.">
</p>

Home gives you at most three pieces of advice, most important first, and each has the button that opens the right page. Every menu of the app starts there; you'll find them below in the same order. The ones marked **Pro** show up only in [Pro mode](#base-or-pro).

### Your PC

- **Live monitor**: usage, clocks, temperatures and power of processor, graphics card, memory, drives and network. It can measure the PC for a whole match and keep lowest, average and highest.
- **Processes**: what's using the PC right now, with priority and closing. In Base it's called Running apps.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/en-monitor.webp" alt="Live monitor: load, frequency, temperature and power of the processor, and the memory in use. Sample values."></td>
    <td width="50%"><img src="assets/readme/en-measure.webp" alt="Live monitor measuring the PC during a game. Sample values."></td>
  </tr>
</table>

### Windows

- **Tweaks**: 100 of them, sorted by category and by risk. The same switch undoes them.
- **Power**: three ready plans (ECO, BALANCED and PERFORMANCE) and every setting of the ones you already have.
- **Personalization**: wallpaper, selection rectangle, taskbar and Start, File Explorer, effects.
- **Services** (Pro): you say what you use on this PC and the app suggests which services shouldn't start.
- **Scheduled tasks** (Pro): what runs by itself, when, and how it went last time.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/en-tweak.webp" alt="The Tweaks page: each tweak with its explanation and switch, and Apply in one go."></td>
    <td width="50%"><img src="assets/readme/en-power.webp" alt="The Power page with the three plans AFLA-ECO, AFLA-BALANCED and AFLA-PERFORMANCE."></td>
  </tr>
</table>

### Programs

- **Programs**: a catalog with 49 recommended apps and a search through all of WinGet. You install them, update them and remove them along with the traces they leave; the Startup tab decides which ones start with the PC.
- **Linux** (Pro): Ubuntu, Debian and other distributions inside Windows, from the terminal or with their desktop.
- **Downloads**: the queue of what the app is downloading.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/en-programs.webp" alt="Programs: the catalog of recommended apps, by category and with their icons."></td>
    <td width="50%"><img src="assets/readme/en-linux.webp" alt="Linux: eight distributions to install, each with its logo."></td>
  </tr>
</table>

### Disk

- **Cleanup**: you see how much each item frees before you choose.
- **Disk space**: how big every folder is, as a list or on a map.
- **Disk test**: read and write speed, with the same tests as CrystalDiskMark.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/en-space.webp" alt="Cleanup: the space you can free and the items to choose from."></td>
    <td width="50%"><img src="assets/readme/en-disktest.webp" alt="The disk test: read and write speed. Sample values."></td>
  </tr>
</table>

### Devices

- **Display**: custom resolutions, even for a single game, refresh rate, colors, HDR and night light.
- **Keyboard** and **Mouse**: what each key and button does, a test that finds the broken ones and, on [supported models](#supported-devices), lights, DPI and battery.
- **Macros** (Pro): keys and clicks you record once and repeat when you want.
- **USB**: what's in each port and what would be faster elsewhere.
- **Network**: speed, latency, lost packets and DNS in about half a minute.
- **Drivers**: versions and updates. In Pro you install the NVIDIA or AMD driver you prefer, older ones included.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/en-devices.webp" alt="Mouse and Keyboard: what each button of the mouse does, its battery, and the keys drawn on screen."></td>
    <td width="50%"><img src="assets/readme/en-display.webp" alt="Display: brightness, contrast, gamma and the other colors, with a test picture."></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/en-network.webp" alt="Network: latency, jitter, lost packets, download, upload and bufferbloat. Sample values."></td>
    <td width="50%"><img src="assets/readme/en-usb.webp" alt="USB: two devices that would do better in another port."></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/en-driver.webp" alt="Drivers: the parts of the NVIDIA driver to install, by choice."></td>
    <td width="50%"><img src="assets/readme/en-macros.webp" alt="Macros: macros switched on, the warning about online games and the button that records keys."></td>
  </tr>
</table>

### Problems

- **Diagnostics**: how stable the PC is, Windows' errors and a diary of what changed day by day.
- **Repairs**: Windows files, network, search, Store and more, one repair at a time. There's also a button that restarts into the BIOS.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/en-repairs.webp" alt="Repairs: Windows files, Windows image, WMI, Microsoft Defender and others, each with its Repair button."></td>
    <td width="50%"><img src="assets/readme/en-backup.webp" alt="Backup: the app's backups and the changes to undo one at a time."></td>
  </tr>
</table>

### App

- **Backup**: saves the PC as it is and undoes changes one by one, to find the one that caused trouble.
- **Logs** (Pro): everything the app did, with the time.
- **Coming next**: what's still missing.
- **Settings**: language, theme, mode, notifications and permissions.

## Base or Pro

You choose the first time you open the app, and you can switch later in Settings › Appearance. Both are free.

**Base** has simple pages and explains every option in plain words. **Pro** shows the technical details, such as the registry value under each tweak, and adds five pages: Services, Scheduled tasks, Linux, Macros and Logs.

<p align="center">
  <img src="assets/readme/en-base-vs-pro.svg" width="100%" alt="The Tweaks page in Base mode and in Pro mode, with a divider that moves between them. Pro shows more tweaks and the registry value under each one.">
</p>

<details>
<summary>The two modes side by side, without animation</summary>
<br>
<table>
  <tr>
    <td width="50%"><img src="assets/readme/en-base.png" alt="Base mode: the Tweaks page with a short explanation under each tweak."><br><b>Base</b></td>
    <td width="50%"><img src="assets/readme/en-pro.png" alt="Pro mode: the same page with the registry key and value under each tweak."><br><b>Pro</b></td>
  </tr>
</table>
</details>

## Install

You need Windows 11 x64, build 26100 or later, on an AMD or Intel processor.

1. **[Download AFLA-TWEAKS-0.5.0-setup.exe](../../releases/download/v0.5.0/AFLA-TWEAKS-0.5.0-setup.exe)**, always the latest version. Older ones are on the [releases page](../../releases).
2. [Check the file](#check-the-file-you-downloaded): it takes one command.
3. Open it. The file isn't signed, so Windows may say "Windows protected your PC": choose "More info" and then "Run anyway", but only if the check went well.
4. Read the legal notice, pick a folder and press Install.

## Security

- **Base works with your account's rights:** it changes your own settings and the PC's power plans, and when something needs more, such as removing some programs, Windows asks you. Pro can also change system settings, and there a separate process does the work with administrator rights, never the window.
- **The original values are saved first.** Before each system change the app writes them in an emergency kit, and with the first change of the day it creates a restore point if System Protection is on.
- **If you change a key or a button, or use the Opposite keys feature of the Keyboard page, the app has to see the keys or buttons you press in every program** to apply the change. It doesn't save them or send them anywhere. The keys you record in a macro stay on the PC in plain text, so don't record passwords.
- **PawnIO is a separate driver.** It reads the temperature of each core and the RAM's chip, only in Pro and only after your yes.
- **GitHub builds the published file** from this public code, with [these steps](.github/workflows/release.yml).

### VirusTotal scan

<!-- BEFORE PUBLISHING 0.5.0: scan AFLA-TWEAKS-0.5.0-setup.exe taken from the draft release, then replace picture, version, date, result, SHA-256 and links here and in README.it.md, and remove the warning. -->

> [!WARNING]
> **Placeholder.** This is the scan of the last trial build, made on the developer's PC. GitHub builds the file you download here, and that one has another SHA-256: its scan will take this place.

<p align="center">
  <a href="https://www.virustotal.com/gui/file/d286f33f46eb90d080cbeb06485f51f1bfdbaf3a649120eb30bfdf357fa80be5"><img src="assets/readme/virustotal.png" width="700" alt="VirusTotal report of the last trial build of version 0.5.0: 0 detections out of 67."></a>
</p>

| Version | 0.5.0, last trial build |
|---|---|
| **Scanned on** | 29 December 2026 |
| **Result** | 0 detections out of 67 |
| **SHA-256** | `d286f33f46eb90d080cbeb06485f51f1bfdbaf3a649120eb30bfdf357fa80be5` |
| **Report** | [Open it on VirusTotal](https://www.virustotal.com/gui/file/d286f33f46eb90d080cbeb06485f51f1bfdbaf3a649120eb30bfdf357fa80be5) |

A scan says what those antivirus engines found that day. It doesn't prove that a file is safe, and a later one can give a different result.

### Check the file you downloaded

Open PowerShell and run this, changing the folder if you saved the file elsewhere:

```powershell
Get-FileHash "$env:USERPROFILE\Downloads\AFLA-TWEAKS-0.5.0-setup.exe" -Algorithm SHA256
```

The long code under "Hash" must be the same as the SHA-256 at the bottom of the [latest release](../../releases/latest); capital letters make no difference. If it isn't, delete the file and don't open it.

## Questions

<details>
<summary><b>Can I undo what I changed?</b></summary>
<br>

A tweak goes back with the same switch. Services, DNS and scheduled tasks are undone one by one from the Backup page, where you also find the app's backups.

</details>

<details>
<summary><b>How do I update it?</b></summary>
<br>

From 0.4.0 on the app updates itself: when you see **Restart to update**, one click is enough. With an older version, download the new file and install it over the one you have. Settings, profile and backups stay.

</details>

<details>
<summary><b>How do I uninstall it?</b></summary>
<br>

From Windows Settings › Apps › Installed apps › AFLA TWEAKS.

</details>

<a name="supported-devices"></a>

<details>
<summary><b>Does it work with my mouse and keyboard?</b></summary>
<br>

Changing what a key or a button does works with all of them. The settings kept inside the device need a supported model: four Attack Shark mice, many Logitech and Razer ones, keyboards that VIA supports and those of ASUS laptops. Only the Attack Shark R5 Ultra was tried for real among the mice. If yours is missing, tell us make and model on Discord.

</details>

<details>
<summary><b>Can I use changed keys and macros in online games?</b></summary>
<br>

Some games don't allow changed keys or Opposite keys, and many forbid macros and can ban the account. Turn them off there.

</details>

<a name="if-windows-doesnt-start"></a>

<details>
<summary><b>What if Windows doesn't start?</b></summary>
<br>

Whatever the reason, try these in order:

1. After two failed starts Windows opens its recovery environment on its own. You can also get there by holding Shift while you choose Restart.
2. If you used Pro, choose Troubleshoot › Advanced options › Command Prompt and put the original values back with the emergency kit:
   1. If BitLocker protects the disk, Windows asks for the recovery key (see step 4).
   2. Look for the folder with `dir "C:\AFLA TWEAKS Ripristino"`. The drive letter may be different there: if it's missing, try D:, E: and so on.
   3. Run the script with the letter you found, for example `"D:\AFLA TWEAKS Ripristino\ripristina.cmd"`.
   4. The script says what it did and writes it to `ripristina.log`. Close the Command Prompt and choose Continue.

   The same instructions are in the folder's LEGGIMI.txt.
3. If that wasn't enough, choose Troubleshoot › Advanced options › System Restore and a point from before the problem. The app's own are called "AFLA TWEAKS - before …".
4. If the PC asks for the BitLocker key, look it up from another device at [aka.ms/myrecoverykey](https://aka.ms/myrecoverykey) with your Microsoft account.
5. As a last resort: Troubleshoot › Reset this PC › Keep my files. You'll have to reinstall your programs.

</details>

## Support the project

Bring questions, problems and ideas to the Discord server. If the app is useful to you, Ko-fi helps it go on, and so does a star on this page.

<p align="center">
  <a href="https://discord.gg/q7MpSYSnTU"><img src="assets/readme/en-discord.png" width="410" alt="Need a hand? Ask anything on the AFLA TWEAKS Discord server."></a>
  <a href="https://ko-fi.com/aflatweaks"><img src="assets/readme/en-kofi.png" width="410" alt="Support AFLA TWEAKS on Ko-fi."></a>
</p>

## Code and license

<details>
<summary><b>Build from source</b></summary>
<br>

You need [Rust](https://rustup.rs/) and Visual Studio Build Tools with the "Desktop development with C++" workload and the Windows 11 SDK.

```powershell
cargo run -p afla-app
```

This starts the development build without installing it. A release build (`cargo run -p afla-app --release`) opened from outside its install folder starts as the installer.

The interface uses [GPUI](https://www.gpui.rs/), the UI framework of the Zed editor, with components from [gpui-kit](https://github.com/longbridge/gpui-component).

</details>

**AFLA DER** develops the app with the help of **Claude (Anthropic)**, an AI assistant that helped design the architecture and write part of the code. The author tests and approves every change and is responsible for it.

Copyright (C) 2026 AFLA DER. The code is free software under the **GNU General Public License v3.0 or later** ([LICENSE](LICENSE)). Libraries, fonts and icons keep [their own licenses](crates/afla-app/licenses.txt). The name "AFLA TWEAKS" and its logo aren't covered by the code license: derived versions must use a different name and logo.
