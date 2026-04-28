import { createConnection } from 'node:net';

const PIPE_PATH = '\\\\.\\pipe\\silvia-com';

/**
 * Send one NDJSON request to silvia-com-mcp.exe over its named pipe and
 * resolve with the parsed response. Retries within the deadline so brief
 * windows where the app is starting up don't drop tool calls.
 *
 * Default deadline is conservative for MCP tool calls (3 s); callers that
 * happen at bridge startup should pass a longer deadline (e.g. 8 s) so
 * Silvia has time to come up before Claude Desktop spawns this process.
 */
export async function sendToApp(req: object, deadlineMs = 3000): Promise<any> {
  const start = Date.now();
  let lastError: unknown;
  while (Date.now() - start < deadlineMs) {
    try {
      const remaining = Math.max(500, deadlineMs - (Date.now() - start));
      return await tryOnce(req, remaining);
    } catch (e: any) {
      lastError = e;
      // ENOENT: pipe doesn't exist (Silvia not started yet).
      // ECONNREFUSED: pipe exists but no listener (Silvia mid-restart).
      if (e?.code === 'ENOENT' || e?.code === 'ECONNREFUSED') {
        await sleep(200);
        continue;
      }
      throw e;
    }
  }
  throw lastError instanceof Error ? lastError : new Error('pipe deadline exceeded');
}

function tryOnce(req: object, timeoutMs: number): Promise<any> {
  return new Promise((resolve, reject) => {
    const socket = createConnection(PIPE_PATH);
    let buffer = '';
    let settled = false;
    const finish = (fn: () => void) => {
      if (settled) return;
      settled = true;
      fn();
    };
    const timeout = setTimeout(() => {
      socket.destroy();
      finish(() => reject(new Error(`pipe timeout after ${timeoutMs}ms`)));
    }, timeoutMs);

    socket.once('connect', () => {
      socket.write(JSON.stringify(req) + '\n');
    });
    socket.on('data', (chunk: Buffer) => {
      buffer += chunk.toString('utf8');
      const newline = buffer.indexOf('\n');
      if (newline === -1) return;
      const line = buffer.slice(0, newline);
      clearTimeout(timeout);
      try {
        const parsed = JSON.parse(line);
        finish(() => resolve(parsed));
      } catch (e) {
        finish(() => reject(e));
      } finally {
        socket.end();
      }
    });
    socket.on('error', (err) => {
      clearTimeout(timeout);
      finish(() => reject(err));
    });
  });
}

function sleep(ms: number): Promise<void> {
  return new Promise((r) => setTimeout(r, ms));
}
