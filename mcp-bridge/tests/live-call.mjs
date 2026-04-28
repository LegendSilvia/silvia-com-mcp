// Diagnostic: run the bundled bridge against the live Silvia and show what
// ListStickers / ListSounds return. Use to verify the agent-facing tools
// see the user's actual library.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';

const __dirname = dirname(fileURLToPath(import.meta.url));
const BRIDGE = resolve(__dirname, '../dist/index.js');

const child = spawn('node', [BRIDGE], { stdio: ['pipe', 'pipe', 'inherit'] });

let buf = '';
const pending = new Map();
child.stdout.on('data', (c) => {
  buf += c.toString('utf8');
  const lines = buf.split('\n');
  buf = lines.pop() ?? '';
  for (const l of lines) {
    if (!l.trim()) continue;
    let msg;
    try {
      msg = JSON.parse(l);
    } catch {
      continue;
    }
    if (msg.id != null && pending.has(msg.id)) {
      pending.get(msg.id)(msg);
      pending.delete(msg.id);
    }
  }
});

function rpc(id, method, params) {
  return new Promise((res) => {
    pending.set(id, res);
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
  });
}

function notify(method) {
  child.stdin.write(JSON.stringify({ jsonrpc: '2.0', method }) + '\n');
}

await rpc(1, 'initialize', {
  protocolVersion: '2024-11-05',
  capabilities: {},
  clientInfo: { name: 'live-diag', version: '1.0' },
});
notify('notifications/initialized');

const stickerCall = await rpc(2, 'tools/call', { name: 'ListStickers', arguments: {} });
console.log('=== ListStickers ===');
console.log(stickerCall?.result?.content?.[0]?.text ?? JSON.stringify(stickerCall, null, 2));

const soundCall = await rpc(3, 'tools/call', { name: 'ListSounds', arguments: {} });
console.log('\n=== ListSounds ===');
console.log(soundCall?.result?.content?.[0]?.text ?? JSON.stringify(soundCall, null, 2));

child.stdin.end();
child.kill();
