# MMK — Mabinogi Mobile kit

A passive DPS meter for Mabinogi Mobile (TW). It reads network traffic through Npcap and
never touches the game process or its memory.

## Requirements
- Windows with [Npcap](https://npcap.com/) installed.
- Rust (stable) and Node.js to build.
- Read access to the decoder, `mmk-core` (a private repository), which `src-tauri/Cargo.toml` takes as a
  git dependency over SSH: Cargo fetches it with git and your SSH key (`CARGO_NET_GIT_FETCH_WITH_CLI=true`).
  To build against a local copy instead, put this in the untracked `src-tauri/.cargo/config.toml`:

  ```toml
  [patch."ssh://git@github.com/miaulightouch/mmk-core.git"]
  mmk-core = { path = "C:/path/to/mmk-core/core" }
  ```

## Develop
```powershell
npm install
npm run dev        # Tauri app (starts the Vite dev server)
npm run dev:ui     # UI only, in a normal browser against a mock backend
npm run build      # dev build
npm run build:release
npm run type-check
npm test           # UI and Rust tests
npm run types      # regenerate src/types.ts from the Rust types (CI checks it is current)
```

## Layout
- `src/` — UI: Vue 3 + TypeScript, Pinia stores, Vue Router (Vite). `src/dev/mock.ts` stands in for the backend in a normal browser during `npm run dev:ui`.
- `src-tauri/` — Tauri app (capture thread, UI events, settings, history, remote view, self-update).
- `proto/` — `mmk-proto`: the contract between the app and its decoder (protobuf, `proto/mmk.proto`). Being phased in: see the boundary redesign.
- `meter/` — `mmk-meter`: fights from the decoder's facts (splitting, per-actor and per-skill numbers, timelines, breaks, who was who). Being phased in, like `proto/`.
- `mmk-core` (private) — capture, decoding and DPS aggregation, and the `mmk-cli` command line.

## Release
MMK ships as one portable `MMK.exe` that updates itself (settings → 關於):
1. Set `[workspace.package] version` in `src-tauri/Cargo.toml` and draft a GitHub release for tag `vX.Y.Z` with its notes.
2. Push the tag. `.github/workflows/release.yml` builds, signs and uploads `MMK.exe`, `MMK.exe.sig` and `latest.json`, then publishes the release.

The workflows read `mmk-core` with a read-only deploy key (secret `MMK_CORE_DEPLOY_KEY`). Releasing also needs the signing key (secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) and its public key (variable `TAURI_UPDATER_PUBKEY`). The app downloads releases without signing in, so they must be public.

## Risk
This is an unofficial tool. Use at your own risk with respect to the game's terms of service.
