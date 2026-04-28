// Bridge smoke test. Verifies that:
//   1. The bundled bridge starts cleanly without Silvia listening on the pipe.
//   2. MCP initialize handshake succeeds.
//   3. tools/list returns the Message tool with the expected schema.
//   4. The tool description is generated even with an empty sticker/sound list
//      (so Claude Desktop never sees a crash-loop bridge).
//
// The bridge writes JSON-RPC on stdout. The startup `fetchStickers`/`fetchSounds`
// calls each take ~8s when Silvia is absent (STARTUP_DEADLINE_MS), so we give
// the spawned process plenty of time before declaring it broken.

import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import { existsSync } from 'node:fs';

const __dirname = dirname(fileURLToPath(import.meta.url));
const BRIDGE = resolve(__dirname, '../dist/index.js');

if (!existsSync(BRIDGE)) {
  console.error(`Bridge not built. Run: npm run bundle`);
  process.exit(2);
}

const TIMEOUT_MS = 20_000;
const tests = [];

function log(step, ok, detail = '') {
  const tag = ok ? '✓' : '✗';
  console.log(`  ${tag} ${step}${detail ? ` — ${detail}` : ''}`);
  tests.push({ step, ok, detail });
}

function send(child, msg) {
  child.stdin.write(JSON.stringify(msg) + '\n');
}

function readLines(child) {
  return new Promise((resolve) => {
    let buf = '';
    const onData = (chunk) => {
      buf += chunk.toString('utf8');
      const lines = buf.split('\n');
      buf = lines.pop() ?? '';
      for (const line of lines) {
        if (line.trim()) {
          let parsed;
          try {
            parsed = JSON.parse(line);
          } catch {
            continue;
          }
          handler(parsed);
        }
      }
    };
    let handler = () => {};
    child.stdout.on('data', onData);
    resolve({
      next() {
        return new Promise((res) => {
          handler = (msg) => {
            handler = () => {};
            res(msg);
          };
        });
      },
    });
  });
}

async function main() {
  console.log(`\nBridge smoke test → ${BRIDGE}`);

  const child = spawn('node', [BRIDGE], {
    stdio: ['pipe', 'pipe', 'pipe'],
  });
  let stderr = '';
  child.stderr.on('data', (c) => {
    stderr += c.toString('utf8');
  });

  let killTimer = setTimeout(() => {
    console.error('\n  ! timeout — killing bridge');
    child.kill('SIGKILL');
  }, TIMEOUT_MS);

  try {
    const reader = await readLines(child);

    // 1. initialize
    send(child, {
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: {
        protocolVersion: '2024-11-05',
        capabilities: {},
        clientInfo: { name: 'smoke', version: '1.0.0' },
      },
    });
    const initResp = await reader.next();
    log(
      'initialize handshake',
      initResp?.result?.serverInfo?.name === 'silvia-com-mcp',
      initResp?.result?.serverInfo
        ? `server=${initResp.result.serverInfo.name}@${initResp.result.serverInfo.version}`
        : 'no serverInfo',
    );

    // 2. notifications/initialized (the SDK expects this before tools/list)
    send(child, { jsonrpc: '2.0', method: 'notifications/initialized' });

    // 3. tools/list
    send(child, { jsonrpc: '2.0', id: 2, method: 'tools/list' });
    const toolsResp = await reader.next();
    const tools = toolsResp?.result?.tools ?? [];
    const byName = Object.fromEntries(tools.map((t) => [t.name, t]));
    log('tools/list returns three tools', tools.length === 3, `got ${tools.length}`);
    log('Message tool registered', !!byName['Message']);
    log('ListStickers tool registered', !!byName['ListStickers']);
    log('ListSounds tool registered', !!byName['ListSounds']);

    const message = byName['Message'];
    log(
      'Message description present',
      typeof message?.description === 'string' && message.description.length > 50,
      `${message?.description?.length ?? 0} chars`,
    );
    log(
      'Message description mentions text + sticker + sound',
      ['text', 'sticker', 'sound'].every((kw) => message?.description?.includes(kw)),
    );
    log(
      'Message description points the agent at ListStickers/ListSounds',
      message?.description?.includes('ListStickers') &&
        message?.description?.includes('ListSounds'),
    );
    log(
      'Message inputSchema declares text/sticker/sound',
      message?.inputSchema?.properties &&
        ['text', 'sticker', 'sound'].every((k) => k in message.inputSchema.properties),
    );
    log(
      'ListStickers takes no required input',
      Object.keys(byName['ListStickers']?.inputSchema?.properties ?? {}).length === 0,
    );
    log(
      'description handles empty sticker list gracefully',
      // Either has the placeholder note, or has stickers (depending on whether
      // a Silvia happens to be running on the test machine).
      message?.description?.includes('No stickers configured yet') ||
        message?.description?.includes('Available stickers'),
    );
  } finally {
    clearTimeout(killTimer);
    child.stdin.end();
    child.kill('SIGTERM');
    await new Promise((res) => child.once('close', res));
  }

  // CR/LF stderr noise from `console.error` is fine; only fail on tests.
  const failed = tests.filter((t) => !t.ok);
  console.log(
    `\n${tests.length - failed.length}/${tests.length} checks passed${failed.length ? ' — FAIL' : ''}`,
  );
  if (failed.length > 0) {
    console.error('\nstderr from bridge:\n' + stderr);
    process.exit(1);
  }
}

main().catch((e) => {
  console.error('smoke test crashed:', e);
  process.exit(2);
});
