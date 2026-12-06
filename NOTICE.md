# Legal Notice, Attribution & Disclaimers

## 1. Independent Clean-Room Open-Source Software

**Ghost Uninstaller** is an independent, clean-room open-source desktop utility written from scratch in Rust and released under the [MIT License](LICENSE).

- **No proprietary third-party code, executables, DLLs, kernel drivers, icons, branding assets, or commercial trace databases** are included in or redistributed with this project.
- All user-interface icons are procedurally drawn vector shapes (`crates/ghost-ui/src/icons.rs`) or original project artwork (`crates/ghost-ui/assets/ghost.ico`).
- All Windows operations use documented Win32 / Shell / Registry / Restart Manager APIs and standard user-mode filesystem monitoring.

---

## 2. Trademarks & Non-Affiliation

Ghost Uninstaller is **not affiliated with, endorsed by, sponsored by, or officially connected to** any third-party software vendor or operating system provider.

All product names, logos, and brands mentioned in documentation or detected on a user's computer remain the property of their respective trademark holders, including without limitation:

- **Microsoft**, **Windows**, **Windows 11**, **Microsoft Edge**, and **Microsoft Office** are registered trademarks of Microsoft Corporation.
- **Google** and **Google Chrome** are trademarks of Google LLC.
- **Mozilla** and **Firefox** are trademarks of the Mozilla Foundation.
- **Revo Uninstaller** is a trademark of VS Revo Group.
- All other third-party names, browser names, and vendor names referenced solely for compatibility or safety safelists belong to their respective owners.

---

## 3. Third-Party Open-Source Dependencies

Ghost Uninstaller builds on permissive open-source Rust crates (primarily MIT and/or Apache-2.0 licensed), including:

| Crate | Purpose | License |
|---|---|---|
| `eframe` / `egui` / `egui_extras` | GPU-accelerated native desktop UI | MIT / Apache-2.0 |
| `windows-sys` | Official Microsoft Win32 FFI bindings | MIT / Apache-2.0 |
| `winreg` | Windows Registry read/write wrapper | MIT |
| `notify` | User-mode `ReadDirectoryChangesW` watcher | CC0-1.0 / Artistic-2.0 |
| `walkdir` | Recursive filesystem traversal | Unlicense / MIT |
| `serde` / `serde_json` | Portable JSON settings, history & trace logs | MIT / Apache-2.0 |
| `chrono` | UTC timestamps for history and backups | MIT / Apache-2.0 |
| `rand` | CSPRNG overwrite passes for file shredding | MIT / Apache-2.0 |
| `rfd` | Native Windows file & folder dialogs | MIT |
| `winresource` | Windows PE `.ico` and version metadata embedding | MIT |

Full license notices for all transitive Cargo dependencies can be inspected at any time via `cargo metadata` or `cargo-about`.

---

## 4. System Modification & Warranty Disclaimer

Ghost Uninstaller performs powerful system maintenance operations, including uninstalling programs, deleting leftover files and Windows Registry entries, modifying startup items, wiping unallocated free disk space, and cryptographically shredding files.

While Ghost Uninstaller includes strict safety layers (protected Windows/vendor/peer-app safelists, Recycle Bin defaults, automatic `.reg` Registry backups, System Restore Point support, and explicit confirmation prompts):

- **THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND**, as set forth in the [MIT License](LICENSE).
- You are solely responsible for reviewing all detected artifacts before confirming deletion and maintaining regular backups of important data.
- Cryptographic file shredding (**Unrecoverable Delete**) permanently destroys data and cannot be undone.
