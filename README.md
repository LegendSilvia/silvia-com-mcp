# silvia-com-mcp

A tray-only Windows companion app that lets Claude Desktop draw transient overlay messages on your screen — chibi sticker, optional chat bubble, optional sound effect.

Claude calls `Message(text, sticker?, sound?)` over MCP. Silvia paints a small overlay near the corner you picked, plays the sticker's attached sound (and any agent-requested layer effect), then disappears. The sticker is chosen by emotion: each one has a free-form description, and the agent gets the live list via dedicated `ListStickers` / `ListSounds` tools.

> **Status:** v0.1 — feature-complete. Six MCP tools live (Message + ListStickers + ListSounds, plus the in-app preview/test commands). All 51 automated checks green (40 Rust, 11 bridge smoke).

![overlay](./_handout.md "See _handout.md §7 for the design language")

## Features

- **Single MCP tool** — `Message(text?, sticker?, sound?)`. The bridge inlines the live sticker + sound library into the tool description, and the agent can also call standalone `ListStickers` / `ListSounds` tools to refresh on demand (no Claude Desktop restart needed once the user adds new stickers).
- **Tabbed settings** — General, Stickers, Sound Library, Appearance, MCP Config.
- **Sticker library** with descriptions ("Use when joyful", "for mild frustration"), drag-reorder, default selection, per-sticker default sound.
- **Sound Library** (Phase 10 add-on) — soundboard for the AI. Batch import, per-sound description so Claude can pick by mood, per-sound volume, layered playback (sticker's own sound + agent-requested sound play simultaneously).
- **Tray-only lifecycle** — autostart on Windows boot, single-instance enforcement, "Pause notifications" toggle in the tray menu and General tab.
- **Theme + scale controls** — three built-in themes (Silvia Dark / Silvia Light / Claude Warm), custom accent + bubble colors, separate sliders for UI scale, sticker scale, and text scale.
- **Self-healing bridge** — 8 s retry deadline at startup, 5 s background poll that updates the tool description if you add stickers or sounds while Claude Desktop is running.

## Stack

- **Tauri 2.10** + **Rust** — desktop shell, tray, named-pipe IPC server, audio (rodio), SQLite (rusqlite, bundled), Windows positioning via `SystemParametersInfo(SPI_GETWORKAREA)` so the overlay never overlaps the taskbar.
- **SvelteKit 2** + **Svelte 5** + **TypeScript** — two routes (`/settings` and `/overlay`), `adapter-static` in SPA mode.
- **Node.js MCP wrapper** with `@modelcontextprotocol/sdk` 1.x, bundled to a single ESM file with esbuild. Claude Desktop has a known incompatibility with Rust-based stdio MCP servers, so the MCP-facing surface is a thin Node script that does nothing but forward over the named pipe `\\.\pipe\silvia-com`.

## Install

Grab the latest installer from [Releases](../../releases) and run it (NSIS, no UAC prompt — installs into `%LOCALAPPDATA%\Programs\Silvia\`).

After install:

1. Open Silvia from the Start menu (it lives in the system tray afterwards).
2. Add a few stickers in the **Stickers** tab (PNG/WebP/JPG/GIF) and write a short emotion description for each.
3. Optionally batch-import some sounds in the **Sound Library** tab.
4. Open the **MCP Config** tab. It auto-detects the bundled bridge path and gives you a copy-paste snippet for `claude_desktop_config.json`. Click **Reveal in Explorer** to find the file.
5. Paste the snippet, restart Claude Desktop. The `Message`, `ListStickers`, and `ListSounds` tools appear in Claude's tool picker.

## Build from source

Prereqs: Node 20+, Rust 1.77+, Visual Studio 2022 Build Tools (for the MSVC linker).

```sh
# Frontend deps
npm install

# Bundle the Node MCP bridge (required — it ships as a Tauri resource)
cd mcp-bridge && npm install && npm run bundle && cd ..

# Dev mode (hot-reload)
npm run tauri dev

# Release installer (NSIS, lands in src-tauri/target/release/bundle/nsis/)
npm run tauri build
```

## Test

```sh
# Rust unit + integration tests (40 checks: db, sounds, stickers, pipe parsing, named-pipe wire protocol)
cd src-tauri && cargo test

# Bridge smoke test — verifies clean startup with no Silvia listening, plus
# the tools/list shape and the agent-facing description (11 checks)
cd mcp-bridge && npm test

# Frontend type-check
npx svelte-check --tsconfig ./tsconfig.json
```

## Project layout

```
src/                Frontend — SvelteKit
  routes/
    settings/+page.svelte   Tabbed settings shell
    settings/tabs/          General, Stickers, SoundLibrary, Appearance, McpConfig
    overlay/+page.svelte    Transient overlay window (transparent, no decorations)
  lib/
    stores.svelte.ts        Reactive Settings store (Svelte 5 runes)
    components/             Reusable form primitives (Slider, ToggleRow, ColorField, …)
src-tauri/          Backend — Rust
  src/main.rs               Tauri entrypoint, plugin registration, command list
  src/db.rs                 SQLite open + idempotent schema migrations
  src/state.rs              Settings struct + AppState (Mutex<Connection> + RwLock<Settings>)
  src/sounds.rs             Sound Library CRUD
  src/stickers.rs           Sticker CRUD + library-sound linking
  src/overlay.rs            Window positioning + sticker/sound resolution
  src/audio.rs              Fire-and-forget rodio playback (one thread per call)
  src/pipe.rs               NDJSON named-pipe server (Message / ListStickers / ListSounds)
  src/tray.rs               Tray menu (Open / Show preview / Pause / Quit)
  src/commands.rs           Tauri command surface (frontend ↔ Rust)
  tests/pipe_protocol.rs    Wire-protocol round-trip tests (real named pipe)
  tauri.conf.json           Bundle config (NSIS, asset protocol scope, two windows)
mcp-bridge/         Node.js MCP stdio wrapper (~150 lines, bundled to one file)
  src/index.ts              MCP tool registration + self-heal polling
  src/pipe.ts               Pipe client with retry on ENOENT/ECONNREFUSED
  tests/smoke.mjs           Headless bridge smoke test
_handout.md         Original v0.1 design spec — read this for the why
```

## Architecture in one paragraph

`silvia-com-mcp.exe` runs as a tray app and owns a Windows named pipe at `\\.\pipe\silvia-com`. Claude Desktop spawns the Node bridge (`mcp-bridge/dist/index.js`) as a stdio MCP server; the bridge accepts MCP tool calls and forwards them as NDJSON requests over the pipe (one request per connection). Silvia parses, executes (show overlay / list stickers / list sounds), and replies with `{ok: true, …}` or `{ok: false, error: …}`. Sticker images and sounds live as files under `%APPDATA%\silvia-com-mcp\{stickers,sounds}\`, with metadata in a SQLite DB next to them. The overlay runs in a transparent always-on-top window and renders a SvelteKit page driven by a single `show-overlay` event from Rust. See `_handout.md` for the full design rationale (§16 lists the traps that informed every architectural choice).

## License

MIT — see [LICENSE](./LICENSE).

## Acknowledgements

- Built on top of the excellent [Tauri 2](https://tauri.app/) and [Svelte 5](https://svelte.dev/).
- MCP transport via [`@modelcontextprotocol/sdk`](https://github.com/modelcontextprotocol/typescript-sdk).
- Inspired by the desire to make a Claude conversation feel a little more present on the desktop.
