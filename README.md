# Ghost Uninstaller

[![License: MIT](https://img.shields.io/badge/License-MIT-A4183A.svg)](LICENSE)
[![Platform: Windows 10/11](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20x64-8B5CF6.svg)](#building-from-source)
[![Language: Rust](https://img.shields.io/badge/Rust-Pure%20Native-CD224C.svg)](#building-from-source)
[![CI](https://github.com/Drakksz/ghost-uninstaller/actions/workflows/ci.yml/badge.svg)](https://github.com/Drakksz/ghost-uninstaller/actions/workflows/ci.yml)

> **Ultra-lightweight (~3.7 MB), Windows 11 Fluent Obsidian & Wine-Red, clean-room open-source Windows uninstaller, leftover scanner, installation tracer, and privacy suite written in pure Rust.**

**English & Português (BR)** built-in with instant 1-click switching. Zero Electron bloat. Zero WebView2 runtime. Zero unsigned kernel drivers. Zero telemetry. One portable Windows executable.

---

## Highlights

- **Windows 11 Fluent Obsidian + Wine Red Aesthetic**: Native `Segoe UI` typography, DWM Obsidian titlebar & Wine-Red border, rounded corners, smooth 210ms Fluent modal entrance motion, and 100% crisp vector icons (zero missing-glyph tofu boxes).
- **3-Step Guided Uninstall Wizard**: Prepare (auto `.reg` backup, System Restore Point, silent option, PWA guard notice) -> Run built-in uninstaller live -> Select Scanning Mode (**Safe / Moderate / Advanced**) -> Compact full-width Leftover Review.
- **High-Precision Leftover Scanner**: Protects Windows system paths, multi-product vendor roots (`Google`, `Microsoft`, `Adobe`, `Steam`, etc.), peer installed apps, and host browsers when removing Chromium/Edge Web Apps (PWAs).
- **5-Tier Native Icon Engine**: Extracts real program icons from absolute/relative `DisplayIcon`, MSI `ProductIcon` (including extensionless ICO headers), nested game/Electron/Squirrel binaries (`bin\x64`, `Binaries\Win64`, `app-*` + `app.ico`), and Start Menu `.lnk` shortcuts.
- **Bilingual (`EN` / `PT-BR`)**: Live language switcher in the header bar and Settings, persisted automatically.
- **Ultra-Lightweight Native Rust**: Single standalone `ghost-uninstaller.exe` (~3.7 MB LTO-stripped) built on GPU-accelerated `eframe`/`egui` and direct Win32 FFI.
- **Native Windows 11 Setup Installer (`GhostUninstaller-Setup.exe`)**: Obsidian Dark + Wine-Red GUI installer written in pure Rust (`crates/ghost-setup`), embedding the compressed executable + Desktop/Start Menu shortcuts + clean Windows Installed Apps registration (`--uninstall-self`).
- **Built-in Native Auto-Updater**: Uses native Windows `WinHTTP` HTTPS (zero extra HTTP crates) to check official GitHub Releases, validates downloaded binaries via `SHA256SUMS.txt` cryptographic checksums, and performs an atomic Windows self-swap with automatic rollback (can be toggled off in Settings).
- **Portable-First**: Stores `settings.json`, `history.json`, `.reg` backups, and JSON trace logs cleanly in `GhostData/` beside the executable.

---

## Modules

| Module | What It Does |
|---|---|
| **All Programs** | Deduplicated 64-bit & 32-bit Win32/MSI inventory with real Windows app icons, full-cell column sorting, Size/Category/Arch/Broken/Hidden filters, **1-click Remove All Broken Entries**, **True Multi-Select (Checkboxes + Ctrl/Shift+Click in Details & Icons views)** with batch uninstall & leftover sweep, Custom Program Groups Manager, Personal Notes, Properties Modal, Modify/Repair, RegEdit jump, 3-Step Uninstall Wizard, Forced Uninstall, Quick Clean Temp shortcut, and HTML/CSV/JSON export. |
| **Deep Leftover Scanner** | Safe / Moderate / Advanced scanning across Registry & Filesystem with Windows, vendor-root, peer-app, and browser-PWA safelists, **Restart Manager (`rstrtmgr.dll`)** lock detection, Registry/Files filter tabs, row right-click menu (Explorer/RegEdit/Add to Exclusions), Recycle Bin safety, multi-key `.reg` backup, and reboot-delete (`MoveFileExW`). |
| **Hunter Mode** | Always-on-top translucent floating crosshair reticle (`WindowFromPoint` + `QueryFullProcessImageNameW`). Point at any open window to identify its app, open the Uninstall Wizard, forced-scan leftovers, stop auto-starting, search online, terminate its PID, or open its folder. |
| **Windows Apps (UWP / MSIX)** | Enumerates Microsoft Store & built-in Appx packages with framework/non-removable filters, batch multi-select removal, optional `Packages\<PFN>` AppData cleanup, **Reset App (`Reset-AppxPackage`)**, **Reset Store (`wsreset`)**, and direct Microsoft Store deep-link. |
| **Browser Extensions** | Scans and removes extensions across Google Chrome, Microsoft Edge, Brave, Vivaldi, Opera, Opera GX, and Mozilla Firefox (resolving Chromium `_locales` names). |
| **Traced Programs** | Pure user-mode Installation Tracer supporting both automatic launcher tracing and live **Manual Start / Stop** monitoring (pre/post Registry + WOW6432Node/Run snapshot diffing + live `ReadDirectoryChangesW` watcher), plus `.tracelog.json` **Export / Import** and 1-click Traced Uninstall. |
| **Autorun & Scheduled Tasks** | Audits `HKCU`/`HKLM`/`WOW6432Node` `Run`/`RunOnce` keys and Startup folders with live `RUNNING`/`INVALID` status detection, Add Startup Entry wizard, non-destructive `StartupApproved` toggling, bulk invalid cleanup, and a dedicated third-party **Scheduled Tasks** manager (shielding `\Microsoft\*` tasks). |
| **Junk Files Cleaner** | Multi-GB Windows Temp & Cache cleaner covering 11 categories (`%TEMP%`, `C:\Windows\Temp`, Windows Update Cache, Delivery Optimization, NVIDIA/AMD/Intel/DirectX GPU Shader Caches, Crash Dumps/Minidumps, WER, Windows Logs & INetCache, Thumbnail Cache, Downloads/Custom pattern matches) with interactive per-category GB chips, permanent delete & Recycle Bin toggles, empty subdir pruning, and smooth 120fps browsing on 50k+ temp files. |
| **Tracks Cleaner** | 50 deep privacy tracks covering Chrome, Edge, Brave, Opera, Opera GX, Vivaldi, and Firefox (Cache, History, Cookies, Autofill/Form Data, Sessions), Windows (Jump Lists, Open/Save Dialog MRU, RegEdit/Paint/WordPad MRU, RunMRU, TypedPaths, WER, DNS, Clipboard, Recycle Bin), Microsoft Office MRU, category filter pills, and optional auto-close running browsers. |
| **Evidence Remover** | Overwrites unallocated free disk space with zeros or CSPRNG random bytes (preserving a 256 MB safety headroom) and cleans temporary wipe blocks automatically. |
| **Unrecoverable Delete** | Drag-and-drop cryptographic file & folder shredder supporting 1-pass Zero, 3-pass DoD 5220.22-M (E), and 7-pass DoD 5220.22-M (ECE) with MFT filename obfuscation. |
| **Windows Tools & Backups** | Responsive Windows 11 launchpad for 18 system utilities, Registry `.reg` backup/restore, System Restore Point creation, Audit History, and optional HKCU Explorer right-click integration. |

---

## Building from Source

Requires Rust (`1.80+`) on Windows (`x86_64-pc-windows-msvc`):

```powershell
git clone https://github.com/Drakksz/ghost-uninstaller.git
cd ghost-uninstaller

# Lint & run unit tests
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build optimized standalone executable (LTO + strip + opt-level="z")
cargo build --workspace --release
```

Output binary:
- `target\release\ghost-uninstaller.exe`

Optional Explorer shell launch flags (registered automatically when enabling Context Menu in Settings):
```powershell
ghost-uninstaller.exe --hunter
ghost-uninstaller.exe --force-uninstall "C:\Path\To\Folder"
ghost-uninstaller.exe --trace "C:\Path\To\setup.exe"
ghost-uninstaller.exe --shred "C:\Path\To\file.bin"
```

---

## Legal Notice, Trademarks & Safety Disclaimer

- **Independent Clean-Room Project**: Ghost Uninstaller is an original open-source Rust application. It contains **no proprietary third-party code, binaries, icons, drivers, or databases** and is **not affiliated with, endorsed by, or sponsored by** Microsoft Corporation or any third-party uninstaller vendor. All third-party trademarks belong to their respective owners. See [NOTICE.md](NOTICE.md) for full legal notices and third-party crate attributions.
- **Safety & Warranty**: Always review leftover items before confirming deletion. The software is provided **"AS IS"**, without warranty of any kind, under the MIT License. See [SECURITY.md](SECURITY.md) for our safety architecture and vulnerability disclosure policy.

---

## Architecture, Contributing & Community

- [AGENTS.md](AGENTS.md) — Workspace architecture, Windows 11 design tokens, system safelist invariants, and self-audit checklist.
- [CONTRIBUTING.md](CONTRIBUTING.md) — Contribution guidelines and verification commands.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — Community standards.
- [SECURITY.md](SECURITY.md) — Safety model and security reporting.
- [NOTICE.md](NOTICE.md) — Copyright, clean-room statement, trademarks, and open-source dependency notices.

## License

Copyright (c) 2026 Drakksz and Ghost Uninstaller Contributors.  
Released under the **MIT License** — see [LICENSE](LICENSE).
