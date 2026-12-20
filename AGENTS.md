# AGENTS.md — Ghost Uninstaller Engineering & Self-Audit Playbook

This document defines the multi-agent workflow, architecture, Windows 11 Obsidian/Wine-Red design rules, safety invariants, and mandatory self-audit checklist for agents and contributors working on **Ghost Uninstaller**.

---

## 0. Mandatory Multi-Agent Collaboration Protocol (Never Work Solo)

**Hard Rule**: Never execute multi-file features, refactors, or release cycles solo as a single agent. Always operate as a coordinated team with clear role separation plus lead self-auditing:

1. **UI / UX & i18n Architect (`win11-ui-architect`)**: Owns `crates/ghost-ui/src/views/*`, `theme.rs`, visual polish, Windows 11 Fluent spacing/motion, vector icons, and EN/PT-BR parity.
2. **Core & Bug-Fix Engineer (`core-bugfixer`)**: Owns `crates/ghost-core/src/*` and `crates/ghost-core/tests/*`, Win32 safety, edge-case hardening, and isolated `TempDir` regression tests.
3. **QA & Bug-Reproduction Engineer**: Independently audits code & runtime flows, reproduces bugs against library/OS internals, writes acceptance checklists, and performs a separate read-only verification pass (`SIGN-OFF: PASS`) before release.
4. **Lead Coordinator & Self-Auditor**: Coordinates parallel delegation, integrates cross-crate changes, runs static/UI/security self-audits (`clippy -D warnings`, `cargo test`, UTF-8 glyph scan, layout audit), builds release artifacts, and verifies final outputs before reporting.
5. **Release & Push Policy (Owner Approved)**: Once a functional update passes the full self-audit (`clippy -D warnings`, `cargo test --workspace`, static UI audit, and dual release build of `ghost-ui` + `ghost-setup`), immediately commit, push to `origin/main`, update Desktop `GhostUninstaller-Setup.exe`, and publish the corresponding GitHub Release with `SHA256SUMS.txt` so the Auto-Updater distributes it automatically.

---

## 1. Repository Layout

```text
ghost-uninstaller/
├── Cargo.toml                 # Workspace (ghost-core + ghost-ui + ghost-setup native Win11 GUI installer; no CLI)
├── AGENTS.md                  # Self-audit rules, invariants & architecture guide
├── README.md                  # GitHub documentation (EN & PT-BR overview)
├── LICENSE                    # MIT License
└── crates/
    ├── ghost-core/            # Pure Rust + Win32 FFI engine (zero GUI dependencies)
    │   ├── src/
    │   │   ├── models.rs      # Data structures, AppSettings, Language (En / PtBr)
    │   │   ├── win32.rs       # DWM Win11 chrome, HICON->RGBA extractor, Restart Manager, Recycle Bin, Hunter Mode, UAC
    │   │   ├── store.rs       # Portable GhostData/ JSON persistence (settings, history, traces, backups)
    │   │   ├── programs.rs    # Win32/MSI uninstall enumeration (deduplicated), launcher, HTML/CSV export
    │   │   ├── leftovers.rs   # Safe/Moderate/Advanced leftover scanner + strict Windows safelists
    │   │   ├── winapps.rs     # Appx (UWP/MSIX) package enumerator & remover
    │   │   ├── extensions.rs  # Chromium & Firefox extension scanner & remover
    │   │   ├── tracer.rs      # User-mode pre/post snapshot + notify ReadDirectoryChangesW installation tracer
    │   │   ├── autorun.rs     # HKCU/HKLM/WOW6432 Run/RunOnce + Startup folders + StartupApproved
    │   │   ├── junk.rs        # Temp, CrashDumps, Shader/Update/Thumbnail cache cleaner
    │   │   ├── tracks.rs      # Windows MRU/WER/DNS/Clipboard/Recycle, Browser caches, MS Office MRU
    │   │   ├── shredder.rs    # 1-pass Zero / DoD 3-pass / DoD 7-pass shredder + Free-Space Evidence Remover
    │   │   └── system_tools.rs# .reg backup/restore, Restore Point, HKCU Explorer Context Menu, 18 Windows Tools
    │   └── tests/core_tests.rs# Isolated tempfile unit test suite (never mutates host registry/apps)
    └── ghost-ui/              # Native Windows 11 Obsidian Dark desktop app (eframe / egui)
        ├── assets/            # ghost.ico (16–256px PE icon), ghost_icon_64.rgba, ghost_256.png
        ├── build.rs           # Embeds ghost.ico and PE version metadata via winresource
        └── src/
            ├── main.rs        # Entrypoint, ViewportBuilder + embedded icon + native Segoe UI font loader
            ├── theme.rs       # Win11 Fluent Obsidian + Wine Red + Violet design tokens & custom widgets
            ├── icons.rs       # 100% vector egui::Painter icon library (ZERO missing-glyph Unicode tofu boxes)
            ├── i18n.rs        # Complete EN & PT-BR localization catalog
            ├── app.rs         # GhostApp state machine, async mpsc workers, icon cache, Win11 sidebar & modals
            └── views/         # Modular per-feature views (programs, apps/ext, tracer/autorun, cleaners, shredder, tools, leftover modal, hunter HUD)
```

---

## 2. Hard Invariants & Safety Rules

1. **Zero Proprietary Code or Assets**: Clean-room MIT Rust implementation only. Never bundle proprietary icons, strings, binaries, or trace databases.
2. **Strict System Safelists & Revo-Grade Precision (`crates/ghost-core/src/leftovers.rs`)**:
   - Always reject `C:\`, `C:\Windows`, `System32`, root `Program Files` / `ProgramData` / `AppData` / `UserProfile`, and the application's own folder.
   - Always reject `HKLM\SOFTWARE\Microsoft*`, `HKCU\SOFTWARE\Microsoft*`, `HKLM\SOFTWARE\WOW6432Node\Microsoft*`, `HKLM\SYSTEM\CurrentControlSet\Control*`, `HKLM\SOFTWARE\Classes\CLSID*`, `DXImageTransform.*`, and `HKLM\SOFTWARE\Policies*`.
   - **Never emit bare `publisher` as a standalone search token** — publisher names are used solely as parent containers (`SOFTWARE\<Publisher>\<Product>`, `AppData\<Publisher>\<Product>`) so uninstalling e.g. `Gemini` (publisher `Google`) NEVER targets `Google Chrome` or `C:\Program Files (x86)\Google`.
   - **Multi-product vendor roots (`MULTI_PRODUCT_VENDORS`)** (`google`, `microsoft`, `adobe`, `steam`, `riot games`, `chrome`, etc.) and **peer-app collision folders** (folders owned by or parent of any other installed program in `ScanContext::other_installed_programs`) are strictly shielded from deletion.
   - **Browser Web Apps (PWAs)** (`chrome_proxy.exe` / `msedge_proxy.exe` / `--uninstall-app-id=`) only scan their dedicated Chromium `Web Applications\_crx_<id>` directory and matching shortcuts — never the host browser folder.
   - Keep generic words (`light`, `client`, `server`, `game`, `pro`, `otc`, etc.) in `STOP_WORDS` and enforce whole-word boundary matching in `Moderate` mode (`Advanced` substring hits start unchecked with `ConfidenceLevel::Low`).
3. **No Duplicate Installed Programs (`crates/ghost-core/src/programs.rs`)**:
   - **Never** scan `HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall` with both `KEY_WOW64_64KEY` and `KEY_WOW64_32KEY` — `HKCU\...\Uninstall` is NOT WOW64-redirected on Windows, so scanning both duplicates every per-user app.
   - Only scan: `HKLM` 64-bit, `HKLM` 32-bit (`WOW6432Node`), and `HKCU` 64-bit, plus semantic deduplication on `(normalized display_name, version, normalized uninstall_string)`.
4. **Destructive Safety**:
   - Every uninstall, leftover deletion, track cleanup, shred, and free-space wipe must go through an explicit confirmation modal.
   - Default to Windows Recycle Bin and automatic `.reg` backup before registry cleanup.
   - Evidence Remover must keep at least a 256 MB free-space reserve and always clean temporary wipe files on completion or cancel.
5. **Isolated Testing Only**:
   - Automated tests must run in `tempfile::TempDir` sandboxes and never modify real installed programs, user files, or host registry entries.
   - **NEVER automate live OS mouse clicks or keyboard input against the running uninstaller binary on the developer's host machine.** Validate GUI layout, modal centering, scrim hit-testing, and popup layering strictly via headless in-memory `egui::Context` tests (`cargo test -p ghost-ui`) with synthetic dummy data, or inside an isolated disposable test VM.

---

## 3. Windows 11 UI / UX Standards

1. **Zero Tofu Boxes (`□`)**:
   - Never rely on arbitrary Unicode emojis or symbols (`▲`, `▼`, `✓`, `🗑`, `🔍`, `⌖`, `⊞`, `⛨`, etc.) that `egui` fonts cannot render.
   - Load Windows native `Segoe UI` (`C:\Windows\Fonts\segoeui.ttf`) as the primary UI font and draw all icons, chevrons, checkmarks, and glyphs with crisp vector geometry in `crates/ghost-ui/src/icons.rs`.
2. **Obsidian + Wine Red + Violet Fluent Palette**:
   - Canvas `#09090E`, Sidebar `#0F0F16`, Surface `#151520`, Elevated `#1D1C2A`, Borders `#2B2538`.
   - Primary accent: **Wine Red** (`#A4183A`, bright `#CD224C`, soft highlight `#F47294`).
   - Secondary accent: **Spectral Violet** (`#8B5CF6`, soft `#A78BFA`).
   - Native Win11 DWM attributes (`DWMWA_USE_IMMERSIVE_DARK_MODE`, `DWMWA_CAPTION_COLOR`, `DWMWA_BORDER_COLOR`, `DWMWA_WINDOW_CORNER_PREFERENCE`).
3. **Alignment & Responsiveness**:
   - **NEVER** call bare `ui.with_layout(Layout::left_to_right(Align::Center), ...)` inside an unbounded vertical container (`CentralPanel`, `ScrollArea`, `card_frame`, `Window`): in `egui`, that allocates 100% of remaining vertical height and centers one row in an empty void. Always use `theme::aligned_row(ui, height, |ui| ...)` (fixed-height `allocate_ui_with_layout`)!
   - Toolbar/filter rows must use `theme::aligned_row(ui, CONTROL_HEIGHT, ...)` with uniform `30px` widget heights so Search, ComboBoxes, and Toggles sit on one centered axis.
   - Card grids (e.g., Windows Tools, Program Icon Grid) must explicitly allocate vertical card columns (`Layout::top_down`) inside chunked horizontal rows — never put cards directly inside `horizontal_wrapped`.
   - **NEVER** spawn a separate `.interactable(true)` scrim `egui::Area` on the same `egui::Order` as an `egui::Window` (clicking the scrim raises it above the modal, dimming the dialog and deadlocking all clicks). Always render modals via `theme::show_modal_dialog` (single-layer `UiKind::Modal` `Area` with `set_modal_layer` + `modal_backdrop_alpha` compensation: `Order::Middle` for primary modals so `ComboBox`/`context_menu` stay on `Order::Foreground` above them, and `Order::Foreground` for confirmation dialogs). Always clamp bounds inside `ctx.screen_rect().shrink(16.0)`, gate openers via `has_locked_primary_modal()` / `close_primary_modals()`, and set `TableBuilder::auto_shrink([false, false])` inside modals.
4. **5-Tier Program Icon Resolution (`crates/ghost-core/src/win32.rs`)**:
   - Resolve `DisplayIcon` (including relative paths like `logo.ico` joined with `InstallLocation` and deferring uninstaller icons like `Steam\uninstall.exe` until primary `.exe`s are checked) -> MSI `ProductIcon` via packed GUID (supporting extensionless ICO headers like `NodeIcon` via `LoadImageW`) -> scored binary/ICO discovery (`bin\x64`, `Binaries\Win64`, Squirrel `app-*` + `app.ico`, embedded-icon verification) -> Start Menu `.lnk` index fallback -> last-resort uninstaller binary.
4. **Full-Cell Clickable Sort Headers**:
   - Every table header cell must allocate the full available header cell rect with `Sense::click()` so clicking anywhere in the column header (including empty space) toggles sort immediately.
5. **Full Bilingual Parity (`EN` / `PT-BR`)**:
   - Every user-visible string in `ghost-ui` must come from `crates/ghost-ui/src/i18n.rs`. Never hardcode untranslated UI strings in views.

---

## 4. Mandatory Self-Audit Checklist (Before Every Release)

Run through this checklist after every substantial change:

- [ ] **No CLI residue**: Workspace contains only `ghost-core` and `ghost-ui`.
- [ ] **Zero tofu glyphs**: Search `crates/ghost-ui/src/` for disallowed Unicode icon/emoji literals outside `icons.rs` — all UI icons use `icons::paint_icon`.
- [ ] **Duplicate check**: Verify `programs::get_installed_programs` returns zero duplicate `(display_name, version)` entries on the host machine.
- [ ] **Real app icons**: Confirm `win32::extract_program_icon_rgba` resolves `.exe`, `.ico`, and subfolder game binaries cleanly with valid alpha.
- [ ] **Header sort UX**: Clicking empty space inside any column header sorts immediately and shows a painted vector chevron (no `□`).
- [ ] **Filter bar alignment**: All filter controls share one vertical center axis and uniform height.
- [ ] **Modal bounds**: Leftover Scanner & confirmation dialogs stay 100% inside viewport at `1040x660` and `1360x840`.
- [ ] **Bilingual coverage**: Toggle `EN` <-> `PT-BR` in top bar and verify every tab, ribbon button, column header, filter, modal, and tool updates immediately.
- [ ] **Clean compile & tests**: `cargo test --workspace` passes 100% with 0 warnings; `cargo build --workspace --release` produces a clean stripped PE binary with embedded `ghost.ico` verified by `inspect_pe_resources`.
