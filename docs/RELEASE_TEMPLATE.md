# Quota Beacon Windows v<version>

Quota Beacon Windows (aggregate edition) is a local-first floating desktop widget for checking **Codex** and **Antigravity** usage limits on Windows.

## Download

- `quota-beacon-windows-unsigned.zip`
- `quota-beacon-windows-unsigned.zip.sha256`

## Install & Usage

1. Verify the ZIP against `quota-beacon-windows-unsigned.zip.sha256`.
2. Extract the entire ZIP to a writable folder (do not run inside the archive) and run `Quota-Beacon.exe`. No installer, administrator rights, Node.js, or Rust are required. Microsoft Edge WebView2 Runtime is required.
3. **Codex:** sign in to Codex Desktop on the same Windows machine to load real quotas automatically.
4. **Antigravity (optional):** install the official `agy` CLI via PowerShell (`irm https://antigravity.google/cli/install.ps1 | iex`), then run `agy` (or `agy login`) to sign in with Google. Missing or signed-out `agy` does not affect the Codex view.
5. Settings, the Codex account vault, and snapshot caches remain in the Windows user data directory. Exit from the system tray before replacing the executable.
6. Because the current build is unsigned, confirm the download came from this repository before accepting any SmartScreen prompt.

## Checks

- Windows product-line preflight passed.
- Frontend and Rust tests passed.
- Web and Windows desktop builds passed.
- Windows ZIP SHA-256 verified.
- Windows extracted-portable-app smoke test completed or explicitly recorded as unverified.
- No macOS, Personal-edition, credential, or private artifacts are attached.
