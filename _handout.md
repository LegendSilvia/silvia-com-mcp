# silvia-com-mcp — Handout for Claude Code

**Project codename:** `silvia-com-mcp`
**Owner:** Tan (Chihuahua-san)
**Target platform:** Windows 10/11, x64, local-only
**Stack:** Tauri 2 + Rust backend, web frontend (Vite + Svelte), Node.js MCP wrapper
**Distribution:** Per-user MSI/NSIS, no admin required
**Audience for this doc:** Claude Code, working through phases sequentially

> **Read this whole document before writing a single line of code.** Then build phase 1 only. Stop. Wait for Tan to test it. Continue phase by phase.

---

## §0 — How to use this handout

This document is the spec. It is opinionated on purpose: every "do this not that" exists because the alternative was considered and rejected for a specific reason. Resist the urge to "improve" the architecture mid-phase — if something genuinely needs to change, surface it to Tan as a question, do not silently refactor.

**Build order is non-negotiable:** the polish-first phases (overlay rendering, animations, sticker pipeline) come *before* breadth (multiple stickers, sound effects, theming). A janky overlay with 50 stickers is a failure; a butter-smooth overlay with 1 sticker is the v0.1 deliverable.

**At the end of every phase, the app must run.** No "this will work once phase 7 lands" half-states. Each phase ends with a runnable artifact Tan can `cargo tauri dev` and poke at.

---

## §1 — One-paragraph summary

`silvia-com-mcp` is a Windows desktop companion app exposing a single MCP tool called **`Message`**. When Claude Desktop calls `Message(text, sticker?)`, the app shows a transient overlay near the screen edge: if `text` is provided, a chat bubble with a small sticker; if `text` is empty, just a big sticker. Stickers are user-managed PNG/WebP files with optional attached sound effects. The app starts minimized to the system tray on Windows boot, and a settings UI lets Tan configure scaling, duration, position, colors, and theme. MCP transport is stdio via a thin Node.js wrapper that forwards calls to the running Rust app over a local named pipe — this works around Claude Desktop's known incompatibility with Rust-based stdio MCP servers.

---

## §2 — Architecture

```
┌──────────────────────────┐         ┌─────────────────────────────────┐
│   Claude Desktop         │  stdio  │   silvia-mcp-bridge (Node.js)   │
│   (MCP client)           │◄───────►│   - @modelcontextprotocol/sdk   │
└──────────────────────────┘         │   - StdioServerTransport        │
                                     │   - exposes one tool: Message   │
                                     └────────────────┬────────────────┘
                                                      │ named pipe
                                                      │ \\.\pipe\silvia-com
                                                      ▼
                              ┌────────────────────────────────────────┐
                              │   silvia-com-mcp.exe (Tauri 2 + Rust)  │
                              │                                        │
                              │   ┌──────────────┐  ┌────────────────┐ │
                              │   │ Pipe server  │  │ Tray icon      │ │
                              │   │ (tokio)      │  │ (tray-icon)    │ │
                              │   └──────┬───────┘  └────────┬───────┘ │
                              │          │                   │         │
                              │          └─────► AppState ◄──┘         │
                              │                  (Mutex)               │
                              │                     │                  │
                              │   ┌────────────┬────┴────┬───────────┐ │
                              │   │            │         │           │ │
                              │   ▼            ▼         ▼           ▼ │
                              │ Settings   Overlay    Sticker     Audio│
                              │  Window    Window    Manager    Player │
                              │ (webview) (webview) (rodio)   (rodio) │
                              │                                        │
                              │  Persistence: SQLite (rusqlite)        │
                              │  Path: %APPDATA%\silvia-com-mcp\       │
                              └────────────────────────────────────────┘
```

### §2.1 Why a Node.js wrapper, not pure Rust MCP?

**Critical compatibility note:** Claude Desktop currently has a known issue where Rust-based MCP servers using stdio disconnect immediately after initialization. The TypeScript `@modelcontextprotocol/sdk` works reliably. Therefore the MCP-facing surface is a thin Node.js script that does nothing but:

1. Speak MCP over stdio with Claude Desktop.
2. Forward every `Message` tool call to the Rust app over a Windows named pipe.
3. Return the response.

**Do not put logic in the wrapper.** It is ~80 lines of glue. All state, persistence, UI, audio, and sticker logic lives in the Rust app.

### §2.2 Why named pipe, not TCP?

No port conflicts. No firewall prompts. No localhost binding. Named pipes on Windows are filesystem-namespaced (`\\.\pipe\silvia-com`) and access-controlled by default to the current user session. This matches the "local only" intent.

### §2.3 Process lifecycle

- **Tauri app is the long-lived process.** It runs in the system tray and owns all state.
- **Node wrapper is short-lived.** Claude Desktop spawns it on demand; it spawns the Tauri app if not running, connects to the pipe, forwards calls.
- **Pipe reconnection is the wrapper's job.** If the pipe is missing, the wrapper waits up to 3 seconds for the app to come up, then errors clearly.

### §2.4 The async ⇄ UI rule

Tauri 2 uses tokio for async. UI updates from background tasks **must** go through `app_handle.emit()` events or `Window` commands — never block the webview thread. The pipe server runs as a `tauri::async_runtime::spawn` task; when it receives a `Message` request, it emits a `show-overlay` event that the overlay window's JS listens for. **This is the #1 thing to get right.** Everything else flows from this pattern.

---

## §3 — Pinned tech stack

| Layer | Choice | Version | Why |
|---|---|---|---|
| Desktop shell | **Tauri** | 2.x | Smaller binary, native feel, Rust backend, modern WebView2 |
| Backend lang | **Rust** | edition 2021, MSRV 1.77.2 | Required by Tauri 2 plugins |
| Frontend lang | **TypeScript + Svelte** | Svelte 5 | Smallest runtime, compile-time reactive, no React-shaped sluggishness |
| Frontend build | **Vite** | 5.x | Tauri's default, fast HMR |
| Styling | **Plain CSS + CSS custom properties** | — | No Tailwind, no UI kit. Polish demands handwritten styles. |
| MCP wrapper | **Node.js + TypeScript** | Node 20+ | Required for Claude Desktop compatibility |
| MCP SDK | **@modelcontextprotocol/sdk** | ^1.0 | Official, stdio transport |
| Persistence | **SQLite via rusqlite** | bundled feature | Single file, no service |
| Async runtime | **tokio** (via Tauri) | — | Standard |
| IPC pipe | **tokio named pipe** | `tokio::net::windows::named_pipe` | Native, async |
| Audio | **rodio** | latest | Simple, plays WAV/MP3/OGG, no setup |
| Tauri plugins | autostart, single-instance, dialog, fs, opener | 2.x | Standard set |

### Do NOT introduce
- **No React.** Svelte was chosen for compile-time reactivity. Adding React doubles the bundle and slows the overlay.
- **No Tailwind.** Polish requires hand-tuned values. Utility classes prevent that.
- **No global state library.** Svelte stores are sufficient.
- **No Electron, no PyQt, no other shell.** Tauri only.
- **No HTTP server in the Rust app.** Named pipe only. No `axum`, no `actix`, no `warp`.
- **No SSE or HTTP MCP transport.** Stdio only, via Node wrapper.

---

## §4 — Project structure

```
silvia-com-mcp/
├── src-tauri/                          # Rust app
│   ├── src/
│   │   ├── main.rs                     # Entry, builder setup, plugin registration
│   │   ├── pipe.rs                     # Named-pipe server, request/response
│   │   ├── state.rs                    # AppState (Mutex<...>), Settings struct
│   │   ├── db.rs                       # SQLite schema, migrations, queries
│   │   ├── stickers.rs                 # Sticker CRUD, file copy into AppData
│   │   ├── audio.rs                    # Rodio playback, sound preview
│   │   ├── overlay.rs                  # show_overlay command, position math
│   │   ├── tray.rs                     # Tray menu, icon, click handlers
│   │   └── commands.rs                 # All #[tauri::command] functions
│   ├── icons/                          # App + tray icons (multiple sizes)
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/
│   │   └── default.json
│   └── build.rs
│
├── src/                                # Svelte frontend
│   ├── lib/
│   │   ├── api.ts                      # Tauri invoke wrappers
│   │   ├── stores.ts                   # Svelte stores (settings, stickers)
│   │   ├── theme.ts                    # CSS-var theme switcher
│   │   └── components/
│   │       ├── Bubble.svelte           # The chat bubble
│   │       ├── Sticker.svelte          # Sticker img + size logic
│   │       ├── Slider.svelte           # Custom range input
│   │       ├── ColorField.svelte       # Color picker
│   │       └── ToggleRow.svelte        # Settings row primitive
│   ├── routes/
│   │   ├── overlay/
│   │   │   ├── +page.svelte            # The transient overlay window
│   │   │   └── overlay.css
│   │   └── settings/
│   │       ├── +page.svelte            # Tabbed settings shell
│   │       ├── tabs/
│   │       │   ├── General.svelte
│   │       │   ├── Stickers.svelte
│   │       │   ├── Appearance.svelte
│   │       │   └── McpConfig.svelte    # Includes copy-snippet
│   │       └── settings.css
│   ├── app.html
│   ├── app.css                         # Global tokens (CSS vars)
│   └── main.ts
│
├── mcp-bridge/                         # Node.js MCP wrapper
│   ├── src/
│   │   ├── index.ts                    # Entry, MCP server setup
│   │   └── pipe.ts                     # Named-pipe client to Rust app
│   ├── package.json
│   ├── tsconfig.json
│   └── README.md                       # How Tan installs it
│
├── docs/
│   └── claude-desktop-config.md        # Sample MCP config, copy-paste
│
├── .gitignore
├── README.md
├── package.json                        # Root: Vite + Svelte deps
├── vite.config.ts
├── svelte.config.js
└── tsconfig.json
```

### Persistent data location

```
%APPDATA%\silvia-com-mcp\
├── settings.db                          # SQLite
├── stickers/
│   ├── <uuid>.png                       # Original sticker file (copied on add)
│   ├── <uuid>.webp
│   └── ...
└── sounds/
    ├── <uuid>.wav
    ├── <uuid>.mp3
    └── ...
```

Sticker and sound files are **copied** into AppData on add, never referenced by their original path. This way the user can delete the source file or move it without breaking the app.

---

## §5 — Database schema

Single SQLite file, three tables. Use `rusqlite` with the `bundled` feature so users don't need a system SQLite.

```sql
-- settings: single-row key-value store, JSON value
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- stickers: one row per sticker
CREATE TABLE IF NOT EXISTS stickers (
    id          TEXT PRIMARY KEY,            -- UUID v4
    name        TEXT NOT NULL,               -- user-editable display name
    file_path   TEXT NOT NULL,               -- relative to %APPDATA%/silvia-com-mcp/stickers/
    sound_id    TEXT,                        -- nullable FK to sounds.id
    is_default  INTEGER NOT NULL DEFAULT 0,  -- bool, the auto-pick when none specified
    sort_order  INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL,               -- ISO 8601
    FOREIGN KEY (sound_id) REFERENCES sounds(id) ON DELETE SET NULL
);

-- sounds: one row per sound effect
CREATE TABLE IF NOT EXISTS sounds (
    id          TEXT PRIMARY KEY,            -- UUID v4
    name        TEXT NOT NULL,
    file_path   TEXT NOT NULL,               -- relative to %APPDATA%/silvia-com-mcp/sounds/
    volume      REAL NOT NULL DEFAULT 0.7,   -- 0.0..1.0
    created_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_stickers_sort ON stickers(sort_order);
```

### Default settings (seeded on first run)

| Key | Default | Type | Notes |
|---|---|---|---|
| `theme` | `"silvia-dark"` | string | one of: `silvia-dark`, `silvia-light`, `claude-warm` |
| `accent_color` | `"#c8a96a"` | string | hex |
| `bubble_bg` | `"#1a1a1f"` | string | hex |
| `bubble_text` | `"#f4ece0"` | string | hex |
| `text_scale` | `1.0` | number | 0.75..1.5 |
| `ui_scale` | `1.0` | number | 0.75..1.5 |
| `duration_ms` | `4500` | number | 1500..15000 |
| `position` | `"bottom-right"` | string | one of: `top-left`, `top-right`, `bottom-left`, `bottom-right` |
| `edge_offset_px` | `24` | number | distance from screen edge |
| `start_minimized` | `true` | bool | minimize to tray on launch |
| `autostart` | `true` | bool | run on Windows boot |
| `default_sticker_id` | `null` | string\|null | falls back to `is_default=1` row |
| `sound_master_volume` | `0.7` | number | 0..1, multiplied with per-sound volume |
| `sound_enabled` | `true` | bool | global mute |

---

## §6 — The MCP tool: `Message`

This is the **only** tool exposed in v0.1. Resist scope creep.

### §6.1 Tool definition (in the Node wrapper)

```typescript
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { z } from "zod";
import { sendToApp } from "./pipe.js";

const server = new McpServer({
  name: "silvia-com-mcp",
  version: "0.1.0",
});

server.registerTool(
  "Message",
  {
    title: "Show a message from Silvia",
    description:
      "Display a transient overlay message on the user's screen. " +
      "If `text` is provided, shows a small chat bubble with a sticker. " +
      "If `text` is empty or omitted, shows a large sticker only. " +
      "Optional `sticker` selects a sticker by name; otherwise the user's default sticker is used.",
    inputSchema: {
      text: z.string().optional().describe("Message body. Leave empty for sticker-only."),
      sticker: z.string().optional().describe("Sticker name. Falls back to default."),
    },
  },
  async ({ text, sticker }) => {
    const result = await sendToApp({ kind: "Message", text, sticker });
    return {
      content: [{ type: "text", text: result.ok ? "Shown." : `Failed: ${result.error}` }],
      isError: !result.ok,
    };
  }
);

const transport = new StdioServerTransport();
await server.connect(transport);
```

### §6.2 Pipe protocol (between wrapper and Rust app)

Newline-delimited JSON, one request per line, one response per line.

**Request from wrapper → Rust:**
```json
{ "kind": "Message", "text": "おかえりなさい", "sticker": "smile" }
```

**Response from Rust → wrapper:**
```json
{ "ok": true }
```
or
```json
{ "ok": false, "error": "Sticker 'smile' not found" }
```

The Rust app responds **immediately after queueing** the overlay show — it does not wait for the animation to finish. This keeps Claude Desktop unblocked.

### §6.3 Auto-sticker semantics — read carefully

| `text` provided? | `sticker` provided? | Behavior |
|---|---|---|
| Yes | Yes | Bubble with `text` + small sticker by that name |
| Yes | No | Bubble with `text` + small **default** sticker |
| No / empty | Yes | **Big sticker only** by that name, no bubble |
| No / empty | No | **Big sticker only** using default, no bubble |

"Empty text" means: the field is missing, `null`, or trims to zero length.

### §6.4 Sound playback

When the overlay shows, look up the sticker's `sound_id`. If present and `sound_enabled` is true, play it through rodio at `sticker.sound.volume * sound_master_volume`. Sound playback is fire-and-forget — never block the overlay show on it.

---

## §7 — The Overlay window

This is **the** make-or-break component. Polish here is the entire point of the v0.1.

### §7.1 Tauri window config

In `tauri.conf.json`, define the overlay window separately from settings:

```json
{
  "label": "overlay",
  "url": "/overlay",
  "title": "",
  "width": 420,
  "height": 240,
  "decorations": false,
  "transparent": true,
  "alwaysOnTop": true,
  "skipTaskbar": true,
  "focus": false,
  "resizable": false,
  "shadow": false,
  "visible": false
}
```

**Critical flags:**
- `decorations: false` — no title bar, no borders.
- `transparent: true` — required for the rounded bubble to have transparent corners. On Windows this requires WebView2 ≥ a recent version (already a Tauri 2 requirement).
- `alwaysOnTop: true` — sits over fullscreen apps.
- `focus: false` — clicking the overlay must not steal focus from the user's typing.
- `skipTaskbar: true` — does not appear in Alt-Tab or taskbar.
- `shadow: false` — we draw our own shadow in CSS.

### §7.2 Show/hide flow

1. Pipe receives `Message` request.
2. Rust validates sticker, looks up settings, builds an `OverlayPayload`:
   ```rust
   struct OverlayPayload {
       text: Option<String>,        // None => big-sticker mode
       sticker_path: PathBuf,        // absolute path
       sound_path: Option<PathBuf>,
       sound_volume: f32,
       duration_ms: u32,
       position: Position,
       edge_offset_px: u32,
       theme_vars: ThemeVars,        // bubble_bg, bubble_text, accent
       text_scale: f32,
       ui_scale: f32,
   }
   ```
3. Rust positions the overlay window using `position` + screen size: e.g., for `bottom-right`, `x = monitor.width - window.width - edge_offset_px`, `y = monitor.height - window.height - edge_offset_px - taskbar_offset`.
4. Rust shows the window (`window.show()`).
5. Rust emits `show-overlay` event with the payload as JSON.
6. Overlay JS listens for `show-overlay`, reads the payload, swaps in the sticker src and text, plays the entrance animation.
7. After `duration_ms`, JS plays the exit animation, emits `overlay-finished` back, Rust hides the window.

If a second `Message` arrives while one is showing, **interrupt** — cancel the current timeout, swap the content with a fast crossfade, restart the timeout. Do not queue.

### §7.3 Animation spec — this is where polish lives

Use CSS keyframes, not JS animation libraries. Hardware-accelerated `transform` and `opacity` only — never animate `top`/`left`/`width`/`height`.

**Entrance (bubble mode), bottom-right example:**
- Duration: 320ms, easing `cubic-bezier(0.16, 1, 0.3, 1)` (the "easeOutExpo" feel)
- Initial: `transform: translateY(16px) scale(0.94); opacity: 0;`
- Final: `transform: translateY(0) scale(1); opacity: 1;`
- Sticker has its own staggered animation: starts 80ms after the bubble, slight overshoot scale `0.85 → 1.05 → 1.0` (use a 3-keyframe rule).

**Exit:**
- Duration: 220ms, easing `cubic-bezier(0.7, 0, 0.84, 0)`
- Reverse direction, slightly faster.

**Sticker-only mode (text empty):**
- Sticker is 2.5× larger.
- Same entrance feel but more bounce — keyframes `scale(0.6) → scale(1.08) → scale(1.0)` over 380ms.
- No bubble drawn.

**Idle micro-motion:** during the visible duration, the sticker has a *very* subtle `transform: translateY(0) → translateY(-2px) → translateY(0)` loop on a 2.4s cycle. Almost imperceptible. This is what makes it feel alive.

### §7.4 Bubble styling (CSS sketch — refine in implementation)

```css
.bubble {
  background: var(--bubble-bg);
  color: var(--bubble-text);
  border-radius: 18px;
  padding: 14px 18px;
  font-family: 'Inter Tight', 'Segoe UI', sans-serif;  /* swap to a more characterful pairing in Phase 4 */
  font-size: calc(14px * var(--text-scale));
  line-height: 1.45;
  max-width: 320px;
  box-shadow:
    0 1px 0 rgba(255, 255, 255, 0.04) inset,
    0 12px 32px rgba(0, 0, 0, 0.32),
    0 2px 8px rgba(0, 0, 0, 0.18);
  backdrop-filter: blur(14px) saturate(140%);
  -webkit-backdrop-filter: blur(14px) saturate(140%);
  border: 1px solid color-mix(in srgb, var(--accent) 18%, transparent);
}
```

The `color-mix` accent border + subtle inset highlight is what gives it the "designed not generated" feel. Hold the line on this kind of detail.

---

## §8 — The Settings window

Single window, four tabs in a left rail. Opens from the tray menu or by clicking the tray icon. **Not** shown on first launch unless the user clicks it — the app starts minimized.

### §8.1 Window config

```json
{
  "label": "settings",
  "url": "/settings",
  "title": "Silvia",
  "width": 920,
  "height": 640,
  "minWidth": 760,
  "minHeight": 540,
  "decorations": true,
  "transparent": false,
  "resizable": true,
  "visible": false,
  "center": true
}
```

Visible defaults to false; the tray-icon click handler shows it.

### §8.2 Tab 1 — General

Plain settings list. Use `ToggleRow` and `Slider` components.

| Field | Control | Range/options |
|---|---|---|
| Start with Windows | toggle | bool — calls `tauri-plugin-autostart` |
| Start minimized to tray | toggle | bool |
| Display duration | slider with ms label | 1500..15000, step 250 |
| Position on screen | 4-button radio (visual quadrant grid) | top-left / top-right / bottom-left / bottom-right |
| Edge offset | slider | 0..100 px |
| Sound effects enabled | toggle | bool |
| Master sound volume | slider | 0..100% |

### §8.3 Tab 2 — Stickers

Grid of cards. Each card shows the sticker thumbnail (96×96), its name, and a small sound icon if a sound is attached.

**Card actions (on hover):**
- Edit name (inline rename)
- Attach/replace sound (file picker)
- Detach sound
- Set as default (badge)
- Delete (confirm modal)

**Top bar:**
- "Add sticker" button — file picker, accepts `.png .webp .jpg .gif`
- Drag-and-drop zone overlay (drop a PNG anywhere on the tab)

**Implementation notes:**
- On add, copy the file into `%APPDATA%\silvia-com-mcp\stickers\<uuid>.<ext>` and insert the row.
- Renaming only updates the `name` column; the file on disk keeps its UUID name. **Never rename the file.**
- Default sticker has a small star badge in the corner.
- Sort order is drag-to-reorder (use a Svelte sortable lib or write 30 lines yourself).

### §8.4 Tab 3 — Appearance

| Field | Control | Notes |
|---|---|---|
| Theme | 3-card radio | `silvia-dark`, `silvia-light`, `claude-warm` (the warm cream/tan palette) |
| Accent color | color swatches + custom hex | Updates `--accent` CSS var live |
| Bubble background | color picker | Updates `--bubble-bg` |
| Bubble text | color picker | Updates `--bubble-text` |
| UI scale | slider | 0.75..1.5, step 0.05 |
| Text scale | slider | 0.75..1.5, step 0.05 |
| Preview button | shows a sample overlay | Triggers a fake `Message` |

A **live preview** at the bottom of the tab — small static rendering of the bubble using the current settings, updates as sliders move. This is high-leverage for polish.

### §8.5 Tab 4 — MCP Config

This is the **copy-snippet** tab. Show:

1. **Status row:** "MCP bridge: ✓ Installed" or "✗ Not installed (run `npm install -g @silvia/com-mcp-bridge`)"
2. **Pipe status:** "Listening on `\\.\pipe\silvia-com`" with a green dot
3. **Copy-paste config block** for `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "silvia": {
      "command": "node",
      "args": ["C:\\Users\\<USER>\\AppData\\Roaming\\silvia-com-mcp\\bridge\\index.js"]
    }
  }
}
```

with a "Copy to clipboard" button.

4. **Path of the user's Claude Desktop config** with a "Reveal in Explorer" button: `%APPDATA%\Claude\claude_desktop_config.json`
5. **Test button:** sends a fake `Message` through the bridge to verify the wiring end-to-end.

---

## §9 — Theme tokens

Define in `src/app.css` as CSS custom properties on `[data-theme="..."]` selectors. Every component reads through `var(--*)` only.

```css
:root {
  /* spacing scale */
  --space-1: 4px; --space-2: 8px; --space-3: 12px;
  --space-4: 16px; --space-5: 24px; --space-6: 32px; --space-8: 48px;

  /* radii */
  --radius-sm: 6px; --radius-md: 12px; --radius-lg: 18px; --radius-pill: 999px;

  /* type */
  --font-display: 'Fraunces', 'Cormorant Garamond', serif;
  --font-body: 'Inter Tight', 'Segoe UI', sans-serif;
  --font-mono: 'JetBrains Mono', ui-monospace, monospace;

  /* motion */
  --ease-out-expo: cubic-bezier(0.16, 1, 0.3, 1);
  --ease-in-quart: cubic-bezier(0.5, 0, 0.75, 0);

  /* user-tunable, see settings */
  --text-scale: 1;
  --ui-scale: 1;
}

[data-theme="silvia-dark"] {
  --bg: #0e0e12;
  --surface: #16161c;
  --surface-2: #1d1d24;
  --border: #2a2a33;
  --text: #f4ece0;
  --text-dim: #a8a39a;
  --accent: #c8a96a;             /* warm gold */
  --accent-soft: #c8a96a33;
  --bubble-bg: #1a1a1f;
  --bubble-text: #f4ece0;
}

[data-theme="silvia-light"] {
  --bg: #faf7f2;
  --surface: #ffffff;
  --surface-2: #f2ede4;
  --border: #e2dccf;
  --text: #1a1a1f;
  --text-dim: #6b6258;
  --accent: #a07c3a;
  --accent-soft: #a07c3a22;
  --bubble-bg: #ffffff;
  --bubble-text: #1a1a1f;
}

[data-theme="claude-warm"] {
  --bg: #f5f0e6;
  --surface: #fbf6ec;
  --surface-2: #ebe2d2;
  --border: #d8cbb3;
  --text: #2b1f12;
  --text-dim: #6b5a44;
  --accent: #cc785c;             /* the Claude clay */
  --accent-soft: #cc785c22;
  --bubble-bg: #fbf6ec;
  --bubble-text: #2b1f12;
}
```

**Use `Fraunces` for the display font** (settings tab headers, the empty-state hero) — it has personality. Body stays `Inter Tight`. This pairing avoids the generic Inter-on-everything look.

---

## §10 — Tray icon and menu

Use `tauri-plugin-tray-icon` (built into Tauri 2). Menu items:

```
Silvia
─────────────
Open Settings
Send Test Message
─────────────
Pause Notifications  [✓]
─────────────
Quit
```

- **Single-click on tray icon:** toggle settings window visibility.
- **Right-click:** show menu.
- **"Pause Notifications"** is a toggleable state in `AppState` — when on, incoming `Message` calls return `{ "ok": true }` but skip the overlay (silently dropped, not an error to the model).

---

## §11 — Autostart and single-instance

### Autostart
Use `tauri-plugin-autostart`. The plugin:
- On Windows, writes a `Run` registry key under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`.
- Toggle it from the General settings tab.
- When the autostart-launched instance starts, read `start_minimized=true` from settings and **do not show any window** — only the tray icon. The pipe server starts as normal.

### Single-instance
Use `tauri-plugin-single-instance`. If a second invocation happens (user double-clicks the .exe), focus the existing instance's settings window instead of starting a duplicate.

---

## §12 — Packaging

Use Tauri's built-in bundler. `cargo tauri build` produces:

- An MSI installer via WiX.
- An NSIS installer (smaller, recommended for v0.1).

**Configure for per-user install:**

In `tauri.conf.json` → `bundle.windows.nsis`:
```json
{
  "installMode": "perMachine",   // change to "currentUser" for no UAC
  "languages": ["English"],
  "displayLanguageSelector": false
}
```

Set `"installMode": "currentUser"` for the no-UAC path. Per-user means it installs to `%LOCALAPPDATA%\Programs\silvia-com-mcp\` and writes registry under `HKEY_CURRENT_USER`.

**The Node MCP bridge** ships as part of the installer:
- Installed to `%APPDATA%\silvia-com-mcp\bridge\`
- The installer copies `index.js` (already bundled with esbuild from `mcp-bridge/dist/`) and `node_modules/@modelcontextprotocol/sdk` (production deps only).
- The settings UI's MCP Config tab reads this exact path and shows it in the copy-snippet.
- **Requirement on the user:** Node.js 20+ must be installed system-wide. Surface this clearly in the Status row of the MCP Config tab — detect via spawning `node --version`. If missing, show a "Install Node.js" link to the official site.

---

## §13 — Build phases

Each phase ends with `cargo tauri dev` producing a runnable artifact. Stop and let Tan test before continuing.

### Phase 1 — Skeleton (1 evening)
- `cargo create-tauri-app` with Svelte + TypeScript template.
- Strip the demo content. Set up CSS tokens (§9).
- Two routes: `/overlay` (placeholder text) and `/settings` (empty tabbed shell).
- Two windows configured per §7.1 and §8.1.
- Tray icon (placeholder PNG), menu with "Open Settings" and "Quit".
- **Done when:** `cargo tauri dev` runs, tray icon appears, clicking "Open Settings" opens the tabbed window, "Quit" exits.

### Phase 2 — Persistence (0.5 evening)
- Add `rusqlite` with `bundled` feature.
- Create the schema from §5.
- Migrations module (just a SQL string for v1, no library needed yet).
- AppData path resolution; create directories if missing.
- Seed default settings.
- **Done when:** First launch creates `%APPDATA%\silvia-com-mcp\settings.db` with seeded settings, second launch reuses it.

### Phase 3 — Pipe server (1 evening)
- `tokio::net::windows::named_pipe` server bound to `\\.\pipe\silvia-com`.
- Newline-delimited JSON read/write loop.
- Accept `{"kind": "Message", ...}` and respond `{"ok": true}` — no overlay yet.
- Log every request (use `log` + `env_logger`, write to `%APPDATA%\silvia-com-mcp\app.log`).
- **Done when:** A throwaway PowerShell script can connect to the pipe, send a JSON line, get a response.

### Phase 4 — Overlay v1 (the polish phase, 2 evenings)
- Implement the overlay route per §7.
- Single hardcoded sticker placeholder PNG.
- Wire pipe → emit `show-overlay` event → overlay shows → auto-hide after settings duration.
- **Implement the full animation spec from §7.3.** This is where polish lives. Don't skimp.
- Position math: support all four corners.
- Sticker-only mode (empty text path).
- **Done when:** Pipe message → bubble appears at the configured corner, animates in, animates out smoothly. Window has zero flicker. No focus stealing.

### Phase 5 — Sticker manager (1.5 evenings)
- Stickers tab UI per §8.3.
- File picker via `tauri-plugin-dialog`.
- Copy-on-add logic, UUID filenames.
- Inline rename, delete with confirm modal.
- Default badge.
- Drag-to-reorder.
- Wire the overlay to use a real sticker by ID, including the default fallback.
- **Done when:** Tan can add 5 PNGs, rename them, set one as default, drag to reorder, delete one. `Message` calls show the right sticker.

### Phase 6 — Sound (0.5 evening)
- `rodio` integration.
- Attach-sound flow: file picker → copy to `sounds/` → set `sticker.sound_id`.
- Volume slider per sticker (in the attach modal).
- Master volume + global mute in General tab.
- Fire-and-forget playback on overlay show.
- **Done when:** Attaching a sound to a sticker plays it when that sticker shows. Master mute silences everything.

### Phase 7 — Settings UI completion (1 evening)
- All controls from §8.2 wired through Tauri commands.
- Live preview in Appearance tab.
- Theme switcher applies via `data-theme` attribute on `<html>`.
- Color pickers update CSS vars.
- Scale sliders update `--text-scale` and `--ui-scale`.
- All settings persist to SQLite immediately on change.
- **Done when:** Every setting roundtrips. Closing/reopening the app preserves state.

### Phase 8 — Tray, autostart, single-instance (0.5 evening)
- `tauri-plugin-autostart` wired to the toggle in General.
- `tauri-plugin-single-instance` registered.
- `start_minimized` honored on launch.
- "Pause Notifications" tray toggle.
- **Done when:** First launch shows nothing. Tray icon click opens settings. Pause toggle silences messages. Reboot → app reappears in tray.

### Phase 9 — MCP bridge (1 evening)
- New Node project in `mcp-bridge/`.
- Implement per §6.1.
- Pipe client: connect with retry (3s timeout), one-shot per call.
- Bundle with esbuild to a single `dist/index.js`.
- Add a `package.json` script `npm run bundle` that produces the dist.
- **Done when:** `claude_desktop_config.json` pointing at the bridge → Claude Desktop sees the `Message` tool → calling it shows an overlay.

### Phase 10 — MCP Config tab + copy snippet (0.5 evening)
- Per §8.5.
- Detect Node, detect bridge install path, show statuses.
- Copy-to-clipboard button.
- "Reveal in Explorer" for `claude_desktop_config.json`.
- "Test message" button — invokes a Tauri command that sends a fake `Message` directly (bypassing the bridge, for diagnostics) and one that goes through the bridge.
- **Done when:** Tan can copy the snippet, paste into Claude Desktop config, and the Test button confirms end-to-end.

### Phase 11 — Polish pass (1 evening)
- Walk through every interaction looking for jank.
- Add hover transitions on every interactive element (200ms ease-out).
- Empty states for stickers ("No stickers yet — drop a PNG here").
- Loading skeletons where async data appears.
- Keyboard nav: Tab order in settings, Esc closes modals.
- Tooltips on the less obvious controls.
- Audit for color contrast (≥ 4.5:1 for body text).
- **Done when:** Tan opens it and goes "おお" (oo). 

### Phase 12 — Packaging (0.5–1 evening)
- Configure NSIS per §12.
- Bundle bridge into the installer payload.
- Set proper version, app id (`com.silvia.commcp`), publisher.
- Build, install, uninstall, reinstall — confirm clean lifecycle.
- Sign the installer if a code-signing cert is available (skip for v0.1 if not).
- **Done when:** `silvia-com-mcp-setup.exe` installs without UAC, app runs, uninstall removes everything except `%APPDATA%\silvia-com-mcp\` (data preserved by design).

**Total estimate: 10–12 evenings of focused work.**

---

## §14 — Definition of done (v0.1)

Eleven concrete checks. All must pass.

1. ☐ Installer runs without UAC prompt.
2. ☐ App starts on Windows boot, only tray icon visible.
3. ☐ Single-click tray icon → settings window appears, decorated, themed.
4. ☐ Adding a `Message` MCP tool to Claude Desktop config makes it appear in Claude's tool list.
5. ☐ Calling `Message("おかえり", "smile")` shows the bubble at the configured corner with the smile sticker, animated, with sound (if attached).
6. ☐ Calling `Message("", "wave")` shows the big wave sticker with no bubble.
7. ☐ Calling `Message("hello")` (no sticker) uses the default sticker.
8. ☐ Calling `Message` rapidly (≥ 3 in 2 seconds) interrupts smoothly — no stacking, no flashing.
9. ☐ Changing position/duration/colors in settings reflects on the next `Message` call.
10. ☐ Adding/renaming/deleting a sticker persists across restart.
11. ☐ Pause Notifications silences overlays without erroring the MCP call.

---

## §15 — Out of scope (do NOT build in v0.1)

The "modernized, smooth, satisfying" goal demands ruthless cuts. All of these are interesting. None are v0.1.

- ❌ Click-through overlay mode
- ❌ Animated GIF / Lottie / video stickers (PNG/WebP/JPG only)
- ❌ Multi-monitor smarts (use primary monitor only — note in settings if needed)
- ❌ Dragging the overlay to reposition it
- ❌ Per-message sound override (only per-sticker)
- ❌ Sticker categories or tagging
- ❌ AI-driven sticker selection from message content
- ❌ Hotkeys / global shortcuts
- ❌ Auto-updater (manual reinstall for v0.1)
- ❌ Telemetry of any kind
- ❌ Cloud sync of stickers/settings
- ❌ Sticker packs / import-export
- ❌ macOS / Linux support
- ❌ A second MCP tool of any kind
- ❌ Notification history / log viewer in the UI
- ❌ "Conversation mode" / chained messages

If Tan asks for any of these, point at this section. They are v0.2+.

---

## §16 — Specific traps to avoid

**Tauri / Rust:**
1. **Don't unwrap in the pipe handler.** Pipe errors must log + return `{ok: false, error: ...}` — never panic the task.
2. **Don't share `rusqlite::Connection` across threads.** Wrap in `Mutex<Connection>` in `AppState` and lock briefly. Or use a connection pool — but for v0.1 a Mutex is fine.
3. **Don't emit events to a hidden window expecting them to queue.** Show the window first, then emit, otherwise the listener may not be attached. The overlay flow must be: `window.show()` → small RAF tick → `emit("show-overlay")`.
4. **Don't use `std::thread::sleep` in a tokio task.** Always `tokio::time::sleep`.
5. **Don't read settings on every overlay show by going to disk.** Cache in `AppState`, invalidate on settings update.

**Frontend / Svelte:**
6. **Don't use `bind:value` for the settings sliders without debouncing the save.** Debounce 250ms — otherwise dragging a slider hits SQLite 100 times.
7. **Don't animate `width`/`height`/`top`/`left`.** `transform` only. Animating layout properties causes paint storms and visible jank — the exact opposite of the polish goal.
8. **Don't load all stickers' file contents in the Stickers tab.** Use the file path as `<img src>` directly via Tauri's asset protocol — let the browser cache.
9. **Don't ship Inter as the only font.** It's the cliché AI-generated look. Use Fraunces for display + Inter Tight for body, both via `@font-face` from local files (don't fetch from Google at runtime).

**MCP / Node bridge:**
10. **Don't `console.log` in the bridge.** Stdio is the protocol — every `console.log` corrupts JSON-RPC. Use `console.error` (stderr) for any logging.
11. **Don't put logic in the bridge.** It's glue. If you find yourself writing more than ~120 lines of TypeScript in `mcp-bridge/`, stop and move it to Rust.
12. **Don't forget `"type": "module"` in `mcp-bridge/package.json`.** The MCP SDK is ESM.

**Packaging:**
13. **Don't ship a `node_modules` with dev dependencies.** Use `npm ci --omit=dev` before bundling, or esbuild to a single file.
14. **Don't hardcode the bridge path in the snippet.** Read it from the actual install location at runtime in the MCP Config tab.

---

## §17 — Resources

**Tauri 2:**
- Docs: https://v2.tauri.app/
- Plugins workspace: https://github.com/tauri-apps/plugins-workspace
- Autostart plugin: https://v2.tauri.app/plugin/autostart/
- Single-instance plugin: https://v2.tauri.app/plugin/single-instance/

**MCP:**
- TypeScript SDK: https://github.com/modelcontextprotocol/typescript-sdk
- Build server tutorial: https://modelcontextprotocol.io/docs/develop/build-server
- Inspector (for testing): `npx @modelcontextprotocol/inspector node dist/index.js`

**Svelte 5:**
- https://svelte.dev/docs/svelte/overview

**rodio (audio):**
- https://docs.rs/rodio/

**Named pipes on Windows:**
- `tokio::net::windows::named_pipe::ServerOptions`

---

## §18 — Tone for development

This app's whole identity is **modernized, smooth, satisfying**. Every commit should hold that line. If a feature would land but feels janky, it doesn't land — it lands when it's smooth. Tan named the project after a character with disciplined-but-warm energy. Code with the same energy: tight, correct, and a little bit beautiful.

When in doubt:
- Choose the option that animates better over the option that has more features.
- Choose the option that fails clearly over the option that fails silently.
- Choose the option Tan can copy-paste over the option that requires reading docs.

Build phase 1. Stop. Wait. しっかり ね.
