# Privacy

Quota Beacon is designed to be local-first and minimal.

## What It Reads

- **Codex:** reads the local Codex Desktop login file from `CODEX_HOME/auth.json` or the user's `.codex/auth.json`, sends the existing access token only to the ChatGPT quota endpoints needed to read Codex usage, and may read the account identifier from the login file or token payload only to set the request header expected by the quota service.
- **Antigravity (optional):** invokes the local official `agy` CLI (`agy usage --json`) with no console window (`CREATE_NO_WINDOW`) to read quota windows and model pool percentages. The app does not read, copy, or store Google credentials or tokens.

## What It Stores

In its own Windows application config directory, Quota Beacon stores:

- widget preferences (locked state, always-on-top state, pinned provider, auto-rotate interval, and theme palette)
- the optional Codex multi-account vault encrypted via Windows DPAPI (when saved by the user)
- local quota snapshot caches used for instant display on startup or view switching (without credentials, tokens, or raw backend responses)

It does not persist user prompts, chat history, Google credentials, raw quota responses, or local auth file paths.

## What It Sends

- **Codex:** calls only these quota-related HTTPS endpoints from the local desktop process:
  - `https://chatgpt.com/backend-api/wham/usage`
  - `https://chatgpt.com/backend-api/wham/rate-limit-reset-credits`
- **Antigravity:** does not send network requests directly; it delegates read-only quota lookup to the locally installed official `agy` CLI.

No telemetry, analytics, crash reporting, or third-party tracking is included.

## Logging

Logs are intentionally generic. They must not include tokens, account IDs, raw backend responses, request headers, local auth paths, or personal file paths.

## Accuracy Boundary

Quota Beacon displays quota windows returned by the Codex quota service and the official Antigravity `agy` CLI. It does not estimate quota from local token usage and does not fabricate values when the response shape is unknown.
