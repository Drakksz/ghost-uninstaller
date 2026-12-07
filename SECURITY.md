# Security Policy

## Supported Versions

| Version | Supported |
|---|---|
| `1.x` (`main`) | Yes |

## Safety Architecture

Ghost Uninstaller is designed with defense-in-depth for system cleanup tasks:

1. **Zero Telemetry & Verified HTTPS Updates**: The application collects zero analytics or usage data. The only optional network request is checking `https://api.github.com/repos/Drakksz/ghost-uninstaller/releases/latest` for new releases (can be disabled in Settings). Auto-updates strictly enforce HTTPS on official GitHub domains and verify the downloaded PE binary against the release's `SHA256SUMS.txt` before performing an atomic self-swap.
2. **Strict Safelists (`crates/ghost-core/src/leftovers.rs`)**:
   - Hard blocks `C:\`, `C:\Windows`, `System32`, top-level `Program Files` / `AppData` / `ProgramData` / `UserProfile`, and Ghost's own directory.
   - Hard blocks critical Registry subtrees (`Microsoft`, `Policies`, `CLSID`, `Interface`, `TypeLib`, `DXImageTransform.*`).
   - Shields multi-product vendor roots (`Google`, `Microsoft`, `Adobe`, `Steam`, etc.), peer installed application folders, and host browsers when removing Chromium/Edge PWAs.
3. **Non-Destructive Defaults**: Leftover removal defaults to the Windows Recycle Bin with automatic `.reg` Registry backups stored locally in `GhostData/Backups/`.
4. **Least Privilege**: Runs cleanly as a standard user and only requests UAC elevation when the user explicitly chooses to elevate for HKLM / System Restore actions.
5. **No Kernel Drivers**: Installation tracing operates strictly in user mode using pre/post snapshots and `ReadDirectoryChangesW`.

## Reporting a Vulnerability or Safety Bypass

If you discover a security vulnerability or a safelist bypass (for example, a leftover scan proposing an unrelated system or vendor directory):

- **Please do NOT post exploit details in public comments first** if it could put users at risk.
- Use **GitHub Private Vulnerability Reporting** under the **Security** tab of `Drakksz/ghost-uninstaller`, or open a clearly labeled security report with reproduction steps and expected vs. actual paths.
- Include your Windows version, Ghost Uninstaller version, and (if applicable) the exact `ScanMode` and target entry metadata.
