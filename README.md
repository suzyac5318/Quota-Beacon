# Quota Beacon

<p align="center">
  <strong>English</strong> | <a href="README.zh-CN.md">简体中文</a>
</p>

[![CI](https://github.com/suzyac5318/Quota-Beacon/actions/workflows/ci.yml/badge.svg)](https://github.com/suzyac5318/Quota-Beacon/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/suzyac5318/Quota-Beacon?display_name=tag)](https://github.com/suzyac5318/Quota-Beacon/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Quota Beacon Windows (Aggregate Edition) is an independently maintained, local-first Tauri floating desktop widget that displays live quota, reset times, local token totals, and customizable quota themes for both **Codex** and **Antigravity**.

> Current Windows version: `1.12.0`

### Codex Quota Preview

<p align="center">
  <img src="docs/images/codex-100.png" width="32%" alt="Codex 100%" />
  <img src="docs/images/codex-50.png" width="32%" alt="Codex 50%" />
  <img src="docs/images/codex-7.png" width="32%" alt="Codex 7%" />
</p>

### Antigravity Quota Preview

<p align="center">
  <img src="docs/images/antigravity-98.png" width="32%" alt="Antigravity 98%" />
  <img src="docs/images/antigravity-55.png" width="32%" alt="Antigravity 55%" />
  <img src="docs/images/antigravity-19.png" width="32%" alt="Antigravity 19%" />
</p>

![Quota Beacon color system](docs/images/quota-beacon-color-system.jpg)

![Quota Beacon dual-view and architecture overview](docs/images/quota-beacon-architecture.jpg)

## Key Features

- **One-Click Dual-View Switching**: A compact Codex / Antigravity toggle pill at the top of the expanded card syncs with the collapsed pill, the 101-step continuous color theme, and the palette preview window.
- **Codex View**: Refreshes live quota every 10 seconds, showing 5-hour remaining quota, weekly quota, reset countdowns, reset credits, local Codex session token totals, and multi-account switching/management.
- **Antigravity View**: Queries quota silently via the official `agy` CLI every 90 seconds independently from Codex (with local snapshot caching for instant display), showing 5-hour and weekly quota, reset times, and the lowest 5-hour primary indicator for Gemini and Claude / GPT pools.
- **Floating Desktop Interaction**: Collapses to a compact pill when idle and expands on hover; supports dragging, always-on-top, position locking, system tray controls, English / Chinese UI switching, palette preview, and theme customization.
- **Performance & Privacy**: Built with anti-throttling optimizations to reduce cold-wake frame drops after losing focus. Shows unavailable or stale states when errors occur—never estimates or fabricates quota—and includes no telemetry, analytics, or third-party tracking.

## Platform Status

| Platform | Package | Branch / Entry | Verification |
| --- | --- | --- | --- |
| Windows | Unsigned portable ZIP (extract & run) | `Windows` ([Download latest Windows release](https://github.com/suzyac5318/Quota-Beacon/releases/latest)) | Verified on Windows 11 |
| macOS | Maintained separately (latest public `v1.9.9`) | [`macos` branch](https://github.com/suzyac5318/Quota-Beacon/tree/macos) · [Download `macos-v1.9.9`](https://github.com/suzyac5318/Quota-Beacon/releases/tag/macos-v1.9.9) | Released independently from `macos` |

This branch maintains **Windows only**. macOS uses its own `macos` branch, `macos-v*` tags, macOS CI, and macOS releases, and is never built or released from this branch.

## Download & Install (Windows 10/11 x64 Portable)

This project ships as a **portable ZIP**—extract and run with no installer, admin privileges, Node.js, or Rust required.

1. Go to [GitHub Releases](https://github.com/suzyac5318/Quota-Beacon/releases) and download `quota-beacon-windows-unsigned.zip` and its matching `.sha256` file from the latest `Quota Beacon Windows v...` release.
2. *(Optional, recommended)* Verify the SHA-256 checksum in PowerShell:

   ```powershell
   Get-FileHash .\quota-beacon-windows-unsigned.zip -Algorithm SHA256
   ```

3. **Extract the entire ZIP** into a writable folder (do not run directly from inside the archive), then launch `Quota-Beacon.exe`.
4. **Requirements**: Windows 10/11 x64 and Microsoft Edge WebView2 Runtime (usually preinstalled on Windows 11; otherwise install from [Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/)).
5. **Unsigned binary warning**: Current builds are unsigned, so Windows may show an "Unknown publisher" or SmartScreen prompt on first launch. Once you confirm the download came from this repository's Releases and the hash matches, click **More info → Run anyway**.
6. **Data & upgrades**: Settings, saved accounts, and cached quota snapshots live in the Windows user data directory and are preserved when replacing the app folder. Exit via the system tray before upgrading; if autostart is enabled, toggle it off and back on after moving the folder.

For additional boundaries and known issues, see [docs/RELEASE.md](docs/RELEASE.md) and [docs/KNOWN-LIMITATIONS.md](docs/KNOWN-LIMITATIONS.md).

## Setup & Usage

### Using Codex Quota

Sign in to Codex Desktop on the same Windows PC, then launch Quota Beacon to automatically read and refresh live quota every 10 seconds. Click the pill in the top-left corner of the expanded card to open the multi-account manager and add, rename, or switch saved accounts.

### Using Antigravity Quota (Optional)

The Antigravity view queries quota read-only through the official `agy` CLI. Not having `agy` installed or signed in does not affect the Codex view.

1. Install the official `agy` CLI in PowerShell:

   ```powershell
   irm https://antigravity.google/cli/install.ps1 | iex
   ```

2. Run `agy` (or `agy login`) in a terminal once to sign in with your Google account.
3. Lookup order: `AGY_CLI_PATH` environment variable → `%LOCALAPPDATA%\agy\bin\agy.exe` → `agy.exe` on `PATH`.

### Quick Controls

- **Expand / Collapse**: Hover over the floating pill to expand; move the mouse away to collapse.
- **Switch View**: Click the Codex / Antigravity icon toggle at the top of the expanded card.
- **Account Manager**: Click the top-left pill while in Codex view.
- **Language & Pin**: Use the top-right buttons to switch between English/Chinese and toggle always-on-top.
- **Palette Preview**: Click the bottom-right icon to preview colors across `0–100%`; click it again, press **Done**, or close the preview window to restore live quota and the previous pin state.
- **System Tray**: Right-click the tray icon to lock position, toggle launch at startup, or quit.

## How It Works & Privacy

- **Codex**: Uses only the existing local Codex Desktop sign-in state to make read-only requests to the quota service.
- **Antigravity**: Invokes only the local official `agy usage --json` CLI silently with no console window; never reads or stores Google credentials or tokens.
- The app never redeems reset credits, modifies account settings, or persists tokens, account IDs, prompts, chat content, raw quota responses, or local auth file paths.

Browser previews use mock data; real quota fetching can only be verified inside the Tauri desktop app with the corresponding client signed in. See [PRIVACY.md](PRIVACY.md) and [SECURITY.md](SECURITY.md) for details. To report a security issue, please use [private security advisories](https://github.com/suzyac5318/Quota-Beacon/security/advisories/new) instead of opening a public issue.

## Development

Prerequisites: Windows, Node.js 20+, Rust stable, and the [Tauri 2 Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm test
npm run build
npm run tauri dev
```

Browser dev mode uses mock data only. To build the Windows portable package:

```bash
npm run package:portable
```

Please read [CONTRIBUTING.md](CONTRIBUTING.md) before contributing. Do not commit local credentials, `.codex`, `.env*`, personal screenshots, `node_modules`, build artifacts, or installers.

## Release

GitHub Actions runs frontend and Windows desktop checks on pushes and PRs. Only `windows-v*` tags on the `Windows` branch produce Windows release artifacts; version commits use `windows-v<version>: <summary>`. Release titles must follow `Quota Beacon Windows v<version>` and contain only the Windows ZIP and SHA-256 files. See [docs/GITHUB-RELEASE-CHECKLIST.md](docs/GITHUB-RELEASE-CHECKLIST.md).

## Origin, License & Trademarks

Quota Beacon is an unofficial community project and is not affiliated with, endorsed by, or sponsored by OpenAI or Google.

Quota Beacon is derived from an upstream open-source project and maintained independently. See [UPSTREAM-NOTICE.md](UPSTREAM-NOTICE.md) for upstream attribution, contribution boundaries, and licensing details. Code is licensed under the [MIT License](LICENSE).

OpenAI, ChatGPT, Codex, Google, and Antigravity are trademarks or product names of their respective owners. They are referenced solely to describe compatibility and do not imply endorsement or partnership.
