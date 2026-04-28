# silvia-com-mcp-bridge

Thin Node.js stdio MCP server. Translates `Message` tool calls from Claude Desktop into named-pipe requests to the running `silvia-com-mcp.exe`.

Why a separate Node process: Claude Desktop has a known incompatibility with Rust-based stdio MCP servers (they disconnect immediately after `initialize`). The TypeScript `@modelcontextprotocol/sdk` works reliably, so the MCP-facing surface is a thin Node script that does nothing but forward to the real app over `\\.\pipe\silvia-com`. All state, persistence, UI, audio, and sticker logic lives in the Rust app — see [§2.1 of the handout](../_handout.md#21-why-a-nodejs-wrapper-not-pure-rust-mcp).

## Build

```sh
npm install
npm run bundle
```

Produces a single self-contained `dist/index.js`.

## Test

```sh
npm test
```

Spawns the bundled bridge with no Silvia listening and verifies it still
initializes cleanly, registers the `Message` tool with the right schema, and
exposes the expected description (so Claude Desktop never sees a crash-loop bridge
when Silvia happens to be off).

## Wire to Claude Desktop

Open the **MCP Config** tab in Silvia — it auto-detects the bundle path and gives you a copy-paste snippet for `claude_desktop_config.json`. Or, manually:

```json
{
  "mcpServers": {
    "silvia": {
      "command": "node",
      "args": ["<absolute path to dist/index.js>"]
    }
  }
}
```

Then restart Claude Desktop. Three tools appear:

| Tool | What it does |
|---|---|
| `Message` | Show overlay (text, sticker, sound — all optional) |
| `ListStickers` | Return live sticker library (names + emotion descriptions + which is default) |
| `ListSounds` | Return live sound effect library |

The `Message` tool description **inlines** the sticker + sound list at registration time so a well-behaved agent can pick by emotion without an extra round-trip. But Claude Desktop session-caches tool descriptions for the lifetime of a conversation, which means a bridge that registered before Silvia was up shows "no stickers" forever in that session. The standalone `ListStickers` / `ListSounds` tools are the escape hatch — calling them always hits the live pipe, no cache. Treat the inlined description as a _hint_ and the tools as _truth_.

## How the self-heal works

The bridge does three things to keep the agent's understanding current:

1. **Generous startup deadline** (`STARTUP_DEADLINE_MS = 8 s`). Claude Desktop sometimes spawns the bridge before the user has launched Silvia; the bridge keeps retrying on `ENOENT`/`ECONNREFUSED` until either Silvia comes up or the deadline expires. If the deadline expires, the tool registers with a placeholder note pointing the agent at `ListStickers` for a fresh fetch.

2. **Background polling** (`POLL_INTERVAL_MS = 5 s`). After registration, the bridge re-fetches stickers + sounds every 5 s. If the snapshot changes (signature compare on the JSON), it calls `Message.update({ description })` and `server.sendToolListChanged()` — Claude Desktop _new conversations_ pick up the fresh description automatically. Existing conversations rely on `ListStickers` / `ListSounds` for live data.

3. **Layered sounds.** The `sound` parameter is an _add-on_, not a replacement: if the chosen sticker has its own attached sound, both play. The Rust `audio::play` spawns a fresh thread + `OutputStream` per call, so layering is just two concurrent threads — no mixer needed.

## Constraints (per §16 of the handout)

- **No `console.log`** — stdio is the protocol. All logging goes to stderr (`console.error`).
- **No business logic** — this file is glue. If it grows beyond ~150 lines, move logic into the Rust app.
- **`"type": "module"`** in `package.json` — the MCP SDK is ESM.
