#!/usr/bin/env node
import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { z } from 'zod';
import { sendToApp } from './pipe.js';

type StickerSummary = {
  name: string;
  description: string | null;
  is_default: boolean;
};

type SoundSummary = {
  name: string;
  description: string | null;
};

// At startup the bridge may race Silvia: Claude Desktop spawns the bridge
// the moment the user opens the app, and Silvia might not be running yet.
// 8 s gives the user time to launch (or for autostart to kick in) before we
// give up and register the tool with no sticker list. Background polling
// (POLL_INTERVAL_MS) self-heals later if Silvia comes up after registration.
const STARTUP_DEADLINE_MS = 8_000;
const POLL_INTERVAL_MS = 5_000;

// Connection state for log dedup. Polling fires every 5 s; without dedup, an
// hour of Silvia-off floods Claude Desktop's MCP log with hundreds of identical
// stack traces. We log once on each up→down or down→up transition only.
type ConnState = 'unknown' | 'up' | 'down';
let connState: ConnState = 'unknown';

function noteConnection(ok: boolean, error?: unknown) {
  if (ok) {
    if (connState === 'down') {
      // §16 trap #10: stderr only — never console.log on stdio (corrupts JSON-RPC).
      console.error('[silvia-mcp-bridge] reconnected to Silvia');
    }
    connState = 'up';
  } else if (connState !== 'down') {
    const code = (error as { code?: string } | undefined)?.code ?? String(error ?? 'unknown');
    console.error(
      `[silvia-mcp-bridge] Silvia not reachable (${code}); polling quietly until it returns…`,
    );
    connState = 'down';
  }
}

async function fetchStickers(deadlineMs = 3_000): Promise<StickerSummary[]> {
  try {
    const resp = await sendToApp({ kind: 'ListStickers' }, deadlineMs);
    if (resp?.ok && Array.isArray(resp.stickers)) {
      noteConnection(true);
      return resp.stickers as StickerSummary[];
    }
    noteConnection(false, new Error(resp?.error ?? 'malformed response'));
  } catch (e) {
    noteConnection(false, e);
  }
  return [];
}

async function fetchSounds(deadlineMs = 3_000): Promise<SoundSummary[]> {
  try {
    const resp = await sendToApp({ kind: 'ListSounds' }, deadlineMs);
    if (resp?.ok && Array.isArray(resp.sounds)) {
      // Don't bump connState to 'up' here — fetchStickers is the canonical
      // signal. ListSounds may not exist on old Silvia builds; silent miss.
      return resp.sounds as SoundSummary[];
    }
  } catch {
    // Silent — fetchStickers already covered the connection state.
  }
  return [];
}

function formatStickers(stickers: StickerSummary[]): string {
  if (stickers.length === 0) {
    return 'No stickers configured yet — ask the user to open the Silvia app and add some in the Stickers tab.';
  }
  return stickers
    .map((s) => {
      const tag = s.is_default ? ' (default)' : '';
      return s.description
        ? `- "${s.name}"${tag}: ${s.description}`
        : `- "${s.name}"${tag}`;
    })
    .join('\n');
}

function formatSounds(sounds: SoundSummary[]): string {
  if (sounds.length === 0) {
    return 'No sound effects configured yet — the user can add some in the Silvia app under Sound Library.';
  }
  return sounds
    .map((s) => (s.description ? `- "${s.name}": ${s.description}` : `- "${s.name}"`))
    .join('\n');
}

function buildMessageDescription(
  stickers: StickerSummary[],
  sounds: SoundSummary[],
): string {
  const head =
    "Display a transient overlay message on the user's screen. " +
    'If `text` is provided, shows a small chat bubble with a sticker. ' +
    'If `text` is empty or omitted, shows a large sticker only. ' +
    "Optional `sticker` selects a sticker by name; otherwise the user's default is used. " +
    'Optional `sound` plays a sound effect from the library alongside the message ' +
    "(layers on top of the sticker's own attached sound, if any). " +
    'If you are unsure what stickers/sounds are available, call ListStickers ' +
    'and ListSounds first — those tools return the live library.';

  const stickerHelp =
    stickers.length === 0
      ? '\n\n(No stickers configured yet — call ListStickers to re-check, or ask the user to add some in the Silvia app.)'
      : '\n\nAvailable stickers (pick the one that matches the emotion behind your message):\n' +
        formatStickers(stickers);

  const soundHelp =
    sounds.length === 0
      ? ''
      : '\n\nAvailable sound effects (optional, pick by mood/situation, or omit for none):\n' +
        formatSounds(sounds);

  return head + stickerHelp + soundHelp;
}

function signature(stickers: StickerSummary[], sounds: SoundSummary[]): string {
  return JSON.stringify({ stickers, sounds });
}

async function main() {
  // Initial fetch: generous deadline so a slow Silvia start doesn't leave
  // the agent staring at a stickerless tool description forever.
  const [stickers0, sounds0] = await Promise.all([
    fetchStickers(STARTUP_DEADLINE_MS),
    fetchSounds(STARTUP_DEADLINE_MS),
  ]);
  let lastSig = signature(stickers0, sounds0);

  const server = new McpServer({
    name: 'silvia-com-mcp',
    version: '0.3.0',
  });

  // ListStickers — agents call this when the inlined description is stale or
  // missing (Claude Desktop session-caches tool schemas, so a bridge that
  // registered before Silvia was up shows "no stickers" forever in that
  // session). This tool always returns live data, no cache.
  server.registerTool(
    'ListStickers',
    {
      title: 'List available stickers',
      description:
        'Returns the live sticker library — names, descriptions (when to use each), ' +
        'and which one is the default. Call this once when starting a conversation ' +
        "if you don't already know the user's stickers, then call Message with the " +
        'name that best matches the emotion of your reply.',
      inputSchema: {},
    },
    async () => {
      const stickers = await fetchStickers();
      return { content: [{ type: 'text', text: formatStickers(stickers) }] };
    },
  );

  // ListSounds — same idea, for the Sound Library. Lets the agent layer
  // soundboard effects on top of Message calls.
  server.registerTool(
    'ListSounds',
    {
      title: 'List available sound effects',
      description:
        'Returns the live sound effect library. Pass any name to the `sound` ' +
        'parameter of Message to layer that effect over the overlay. Sounds are ' +
        'optional — Message works without them.',
      inputSchema: {},
    },
    async () => {
      const sounds = await fetchSounds();
      return { content: [{ type: 'text', text: formatSounds(sounds) }] };
    },
  );

  const messageTool = server.registerTool(
    'Message',
    {
      title: 'Show a message from Silvia',
      description: buildMessageDescription(stickers0, sounds0),
      inputSchema: {
        text: z.string().optional().describe('Message body. Leave empty for sticker-only.'),
        sticker: z.string().optional().describe('Sticker name. Falls back to default.'),
        sound: z
          .string()
          .optional()
          .describe('Sound effect name from the library. Optional add-on layer.'),
      },
    },
    async ({ text, sticker, sound }) => {
      try {
        const result = await sendToApp({ kind: 'Message', text, sticker, sound });
        if (result?.ok) {
          return { content: [{ type: 'text', text: 'Shown.' }] };
        }
        return {
          content: [{ type: 'text', text: `Failed: ${result?.error ?? 'unknown'}` }],
          isError: true,
        };
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        return {
          content: [{ type: 'text', text: `Bridge error: ${msg}` }],
          isError: true,
        };
      }
    },
  );

  // Self-heal: poll periodically so if the user edits stickers/sounds (or
  // boots Silvia *after* Claude Desktop), the Message tool description
  // refreshes for any *new* conversations. Existing conversations get
  // covered by the standalone ListStickers/ListSounds tools — those always
  // hit the pipe live.
  const interval = setInterval(async () => {
    const [stickers, sounds] = await Promise.all([fetchStickers(), fetchSounds()]);
    const sig = signature(stickers, sounds);
    if (sig !== lastSig) {
      lastSig = sig;
      // RegisteredTool.update() fires `notifications/tools/list_changed`
      // internally, so calling sendToolListChanged() here would deliver the
      // notification twice (visible as duplicate entries in Claude Desktop's
      // MCP log). One update is enough.
      messageTool.update({ description: buildMessageDescription(stickers, sounds) });
      console.error(
        `[silvia-mcp-bridge] refreshed Message description (${stickers.length} stickers, ${sounds.length} sounds)`,
      );
    }
  }, POLL_INTERVAL_MS);
  // Don't keep the process alive solely for the polling timer.
  if (typeof interval.unref === 'function') interval.unref();

  const transport = new StdioServerTransport();
  await server.connect(transport);
}

main().catch((err) => {
  console.error('[silvia-mcp-bridge] fatal:', err);
  process.exit(1);
});
