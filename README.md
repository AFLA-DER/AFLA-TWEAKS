<p align="center">
  <img src="assets/icons/flag-gb.svg" height="14" alt=""> <b>English</b> · <img src="assets/icons/flag-it.svg" height="14" alt=""> <a href="README.it.md">Italiano</a>
</p>

<p align="center">
  <img src="../../raw/stats/banner.png" width="100%" alt="AFLA TWEAKS: monitor, clean and optimize Windows 11. Free, open source, works offline. Project stats: total downloads and GitHub stars, updated daily.">
</p>

<p align="center">
  <a href="../../releases/latest"><img src="assets/readme/en-download.png" width="300" alt="Download AFLA TWEAKS for Windows 11"></a>
</p>

<p align="center">
  <a href="#base-or-pro">Base or Pro</a> ·
  <a href="#install">Install</a> ·
  <a href="#help-and-support">Help and support</a>
</p>

AFLA TWEAKS is a desktop app for Windows 11 that shows what your PC is doing, frees space and applies tweaks you can undo with one click. It works offline and needs no account; it sends no usage data, and it goes online only after you say yes.

> [!NOTE]
> **Alpha.** In Base mode AFLA TWEAKS changes only what Windows lets your account change without an administrator: your own settings, and the power plans, which are the same for the whole PC. Since 0.2.0, Pro mode can also change system settings with administrator rights: a separate process makes those changes, never the window. Before each one the app saves the original values in an emergency kit, and with the first one of the day it creates a restore point if System Protection is on. Since 0.3.0 Pro can also change services, scheduled tasks and the DNS, clear event logs, run repairs and install drivers. Since 0.4.0 it can copy the drivers and put them back, and read the temperature of each core with PawnIO, a separate driver installed only after a yes. Since 0.5.0 it can set many services at once from what you say you use, install Linux distributions with Microsoft's commands, change the settings kept inside some mice and keyboards and play keyboard macros. In both modes it can change what keys and buttons do: for that it sees the keys pressed in every program, and it neither saves nor sends them. The [0.5.0 release notes](docs/release-notes/0.5.0.md) list what's new and what has not been tested yet.

<p align="center">
  <img src="assets/readme/en-home.png" width="100%" alt="The Home page in Pro mode: active tweaks (34 of 39), downloads, a notification about low disk space, the greeting, the search box and three pieces of advice with a button each.">
</p>

## Base or Pro

You pick a mode the first time you open the app, and you can switch whenever you like in Settings › Appearance.

**Base** is made for new users: simple pages, every option explained in plain words. **Pro** is for experts and shows every technical detail, such as the registry key and value under each tweak, plus five extra pages: Services, Scheduled tasks, Linux, Macros and Logs.

<p align="center">
  <img src="assets/readme/en-base-vs-pro.svg" width="100%" alt="The Tweaks page in Base mode and in Pro mode, with a divider that moves between them. Pro shows more tweaks and the registry value under each one.">
</p>

<details>
<summary>The two modes side by side, without animation</summary>
<br>
<table>
  <tr>
    <td width="50%"><img src="assets/readme/en-base.png" alt="Base mode, for new users: the Tweaks page with a short explanation under each tweak."><br><b>Base</b>, for new users</td>
    <td width="50%"><img src="assets/readme/en-pro.png" alt="Pro mode, for experts: the same page with the registry key and value under each tweak."><br><b>Pro</b>, for experts</td>
  </tr>
</table>
</details>

## Install

You need Windows 11 x64, build 26100 or later, on an AMD or Intel processor.

1. Download `AFLA-TWEAKS-0.5.0-setup.exe` from [Releases](../../releases/latest).
2. Check that its SHA-256 hash matches the one written in the release:

   ```powershell
   Get-FileHash .\AFLA-TWEAKS-0.5.0-setup.exe -Algorithm SHA256
   ```

3. Open the file. It isn't signed yet, so Windows SmartScreen may say "Windows protected your PC": choose "More info" and then "Run anyway", but only if the hash matched.
4. Read the legal notice, pick a folder (the default is `%LOCALAPPDATA%\Programs\AFLA TWEAKS`) and press Install.

From 0.4.0 on the app updates itself: it downloads the new version, checks it and shows **Restart to update**. Older versions update by hand: open the newer file and press Update. Settings, profile and backups stay. To uninstall, go to Windows Settings › Apps › Installed apps › AFLA TWEAKS.

## If Windows doesn't start

In Base the optimizations change only settings of your account. The ones with administrator rights, in Pro, change system settings, and their original values stay in `C:\AFLA TWEAKS Ripristino`. If Windows doesn't start for any reason, try these in order:

1. After two failed starts Windows opens the Windows Recovery Environment on its own. You can also get there by holding Shift while you choose Restart.
2. If you used Pro optimizations, choose Troubleshoot › Advanced options › Command Prompt and run `ripristina.cmd` from the `AFLA TWEAKS Ripristino` folder (the drive letter there may not be C:):
   1. If the disk is protected by BitLocker, Windows asks for the recovery key (see step 4).
   2. Look for the folder with `dir "C:\AFLA TWEAKS Ripristino"`. If it is not there, try D:, E: and so on.
   3. Run the script with the letter you found, for example `"D:\AFLA TWEAKS Ripristino\ripristina.cmd"`.
   4. The script says what it did and writes it to `ripristina.log`. Close the Command Prompt and choose Continue to start Windows.

   The same instructions are in the folder's LEGGIMI.txt.
3. Otherwise, or if that wasn't enough, choose Troubleshoot › Advanced options › System Restore and pick a restore point from before the problem; the ones AFLA TWEAKS creates are called "AFLA TWEAKS - before …".
4. If the PC asks for the BitLocker recovery key, look it up from another device at [aka.ms/myrecoverykey](https://aka.ms/myrecoverykey) with your Microsoft account.
5. As a last resort: Troubleshoot › Reset this PC › Keep my files. You'll have to reinstall your programs.

## Help and support

Questions, problems and ideas go to the Discord server. AFLA TWEAKS is free, and if it helps you, Ko-fi is how you keep it going.

<p align="center">
  <a href="https://discord.gg/q7MpSYSnTU"><img src="assets/readme/en-discord.png" width="410" alt="Need a hand? Ask anything on the AFLA TWEAKS Discord server."></a>
  <a href="https://ko-fi.com/aflatweaks"><img src="assets/readme/en-kofi.png" width="410" alt="Support AFLA TWEAKS on Ko-fi."></a>
</p>

## Build from source

You need [Rust](https://rustup.rs/) and Visual Studio Build Tools with the "Desktop development with C++" workload and the Windows 11 SDK.

```powershell
cargo run -p afla-app
```

That starts the development build, which runs straight away without installing. A release build (`cargo run -p afla-app --release`) started from outside its install folder opens the installer instead.

Built with [Rust](https://www.rust-lang.org/) and [GPUI](https://www.gpui.rs/), the UI framework of the Zed editor, with components from [gpui-kit](https://github.com/longbridge/gpui-component).

## AI-assisted development

**AFLA DER** develops AFLA TWEAKS with the help of **Claude (Anthropic)**, an AI coding assistant. The AI helped design the architecture and write part of the code; the author tests and approves every change and is responsible for it.

## License

Copyright (C) 2026 AFLA DER

AFLA TWEAKS is free software under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`); the full text is in [LICENSE](LICENSE).

The Rust libraries, the fonts (Archivo, JetBrains Mono and OpenDyslexic, SIL Open Font License, in `assets/fonts`) and the icons (Lucide, ISC; Simple Icons, CC0) keep their own licenses. They're listed in [crates/afla-app/licenses.txt](crates/afla-app/licenses.txt) and in the app under Settings › About › Licenses.

The name **"AFLA TWEAKS"** and its logo aren't covered by the code license: derived versions must use a different name and logo.
