# Contributing to Ghost Uninstaller

Contributions, bug reports, translations, and pull requests are welcome!

## License Agreement for Contributions

By submitting a pull request or patch to this repository, you agree that your contribution is original work (or properly licensed compatible open-source code) and will be licensed under the project's [MIT License](LICENSE). Never submit proprietary third-party code, icons, binaries, or trace databases.

## Engineering Guidelines

1. **Workspace Boundary**: Keep `ghost-core` free of GUI dependencies so all Win32 logic stays cleanly modular and unit-tested. Keep the workspace strictly `ghost-core` + `ghost-ui` (no separate CLI crate).
2. **Never Weaken Safelists**: Never relax system path, vendor-root, peer-app collision, browser-PWA, or Registry safelists in `crates/ghost-core/src/leftovers.rs`.
3. **Zero Tofu Boxes (`□`)**: Use vector icons in `crates/ghost-ui/src/icons.rs` instead of raw Unicode emoji/symbol characters in UI code.
4. **Full Bilingual Parity (`EN` / `PT-BR`)**: Put every user-visible string in `crates/ghost-ui/src/i18n.rs` with both English and Portuguese (Brazil) translations.
5. **Isolated Unit Tests**: Write unit tests using `tempfile::TempDir` in `crates/ghost-core/tests/core_tests.rs`. Never mutate real host programs, user files, or registry keys in tests.
6. **Mandatory Pre-PR Verification**:
   ```powershell
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo build --workspace --release
   ```

See [AGENTS.md](AGENTS.md) for the complete architecture reference and self-audit checklist.
