<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';

  type McpStatus = {
    pipeListening: boolean;
    nodeVersion: string | null;
    bridgePath: string | null;
    claudeConfigPath: string;
  };

  let status = $state<McpStatus | null>(null);
  let copied = $state(false);
  let errorMsg = $state<string | null>(null);
  let testing = $state(false);

  async function refresh() {
    try {
      status = await invoke<McpStatus>('get_mcp_status');
    } catch (e) {
      errorMsg = `Status check failed: ${e}`;
    }
  }

  onMount(refresh);

  // Convert any path to a JSON-string-safe escaped-backslash form, since
  // claude_desktop_config.json conventionally uses Windows-style paths.
  function pathToJsonLiteral(p: string): string {
    return p.replace(/[\\/]/g, '\\\\');
  }

  function buildSnippet(bridgePath: string): string {
    const p = pathToJsonLiteral(bridgePath);
    return `{
  "mcpServers": {
    "silvia": {
      "command": "node",
      "args": ["${p}"]
    }
  }
}`;
  }

  async function copySnippet() {
    if (!status?.bridgePath) return;
    try {
      await navigator.clipboard.writeText(buildSnippet(status.bridgePath));
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch (e) {
      errorMsg = `Copy failed: ${e}`;
    }
  }

  async function reveal(path: string) {
    try {
      await invoke('reveal_in_explorer', { path });
    } catch (e) {
      errorMsg = `Reveal failed: ${e}`;
    }
  }

  async function test() {
    if (testing) return;
    testing = true;
    try {
      await invoke('preview_overlay');
    } catch (e) {
      errorMsg = `Test failed: ${e}`;
    } finally {
      testing = false;
    }
  }
</script>

<h1>MCP Config</h1>
<p class="hint">
  Wire Silvia to Claude Desktop. The bridge is a thin Node process that translates MCP-over-stdio
  into named-pipe calls into the running app. See <code>_handout.md</code> §2.1 for why the bridge
  exists.
</p>

{#if errorMsg}
  <div class="error" role="alert">
    {errorMsg}
    <button class="error-dismiss" onclick={() => (errorMsg = null)} aria-label="dismiss">×</button>
  </div>
{/if}

{#if status}
  <div class="section-head">
    <h2>Status</h2>
    <button class="action" onclick={refresh}>Refresh</button>
  </div>

  <div class="status-list">
    <div class="status">
      <span class="dot" class:on={status.pipeListening}></span>
      <div class="status-text">
        <div class="status-label">Pipe</div>
        <div class="status-value">
          <code>\\.\pipe\silvia-com</code>
          <span class:ok={status.pipeListening} class:bad={!status.pipeListening}>
            {status.pipeListening ? 'listening' : 'not listening'}
          </span>
        </div>
      </div>
    </div>

    <div class="status">
      <span class="dot" class:on={status.nodeVersion != null}></span>
      <div class="status-text">
        <div class="status-label">Node.js</div>
        <div class="status-value">
          {#if status.nodeVersion}
            <span class="ok">{status.nodeVersion}</span>
          {:else}
            <span class="bad">not found on PATH</span>
            <a href="https://nodejs.org/" target="_blank" rel="noreferrer">Install Node 20+</a>
          {/if}
        </div>
      </div>
    </div>

    <div class="status">
      <span class="dot" class:on={status.bridgePath != null}></span>
      <div class="status-text">
        <div class="status-label">Bridge bundle</div>
        <div class="status-value">
          {#if status.bridgePath}
            <code class="path">{status.bridgePath}</code>
          {:else}
            <span class="bad">not built</span>
            <span class="hint-inline"
              >Run <code>npm install</code> + <code>npm run bundle</code> in
              <code>mcp-bridge/</code></span
            >
          {/if}
        </div>
      </div>
    </div>
  </div>

  {#if status.bridgePath}
    <h2>Configuration</h2>
    <p class="hint">Add this to your <code>claude_desktop_config.json</code>:</p>
    <div class="snippet-block">
      <pre>{buildSnippet(status.bridgePath)}</pre>
      <button class="copy-btn" class:copied onclick={copySnippet}>
        {copied ? 'Copied ✓' : 'Copy'}
      </button>
    </div>
  {/if}

  <h2>Claude Desktop config</h2>
  <div class="path-row">
    <code class="path">{status.claudeConfigPath}</code>
    <button
      class="action"
      onclick={() => status && reveal(status.claudeConfigPath)}
    >Reveal in Explorer</button>
  </div>
  <p class="hint">
    After pasting the snippet above into that file, fully restart Claude Desktop. The
    <code>Message</code> tool should appear in the tool picker.
  </p>

  <h2>Test</h2>
  <button class="primary" onclick={test} disabled={testing}>
    {testing ? 'Working…' : 'Show preview overlay'}
  </button>
  <p class="hint">
    Bypasses the bridge — fires a Message directly through the app to verify the local half is
    healthy.
  </p>
{:else}
  <p class="loading">Loading…</p>
{/if}

<style>
  h1 {
    font-family: var(--font-display);
    font-size: 32px;
    font-weight: 400;
    margin: 0 0 var(--space-1);
    color: var(--text);
  }
  h2 {
    font-family: var(--font-display);
    font-size: 16px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin: var(--space-5) 0 var(--space-2);
    color: var(--text-dim);
  }
  .hint {
    color: var(--text-dim);
    margin: 0 0 var(--space-4);
    font-size: 13px;
    max-width: 640px;
  }
  .hint-inline {
    color: var(--text-dim);
    font-size: 12px;
  }
  .loading {
    color: var(--text-dim);
  }
  code {
    font-family: var(--font-mono);
    font-size: 12px;
    background: var(--surface-2);
    padding: 1px 6px;
    border-radius: var(--radius-sm);
  }

  .error {
    background: color-mix(in srgb, #f04438 16%, var(--surface));
    border: 1px solid color-mix(in srgb, #f04438 35%, transparent);
    color: var(--text);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    margin-bottom: var(--space-4);
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-3);
    font-size: 13px;
  }
  .error-dismiss {
    background: transparent;
    color: var(--text);
    border: none;
    font-size: 18px;
    cursor: pointer;
    padding: 0 var(--space-2);
    line-height: 1;
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    max-width: 640px;
  }
  .section-head h2 {
    margin: var(--space-5) 0 var(--space-2);
  }

  .status-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    max-width: 640px;
    margin-bottom: var(--space-3);
  }
  .status {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-3);
    align-items: start;
    padding: var(--space-3) var(--space-4);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #f04438;
    margin-top: 6px;
    flex-shrink: 0;
    box-shadow: 0 0 0 0 #f04438;
    transition: background 200ms var(--ease-out-expo), box-shadow 200ms var(--ease-out-expo);
  }
  .dot.on {
    background: #4ade80;
    box-shadow: 0 0 0 4px color-mix(in srgb, #4ade80 25%, transparent);
  }
  .status-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .status-label {
    font-size: 14px;
    color: var(--text);
    font-weight: 500;
  }
  .status-value {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
    font-size: 12px;
    color: var(--text-dim);
  }
  .ok {
    color: #4ade80;
  }
  .bad {
    color: #f87171;
  }
  .path {
    word-break: break-all;
    color: var(--text);
  }
  a {
    color: var(--accent);
    text-decoration: none;
  }
  a:hover {
    text-decoration: underline;
  }

  .snippet-block {
    position: relative;
    max-width: 640px;
    margin-bottom: var(--space-3);
  }
  .snippet-block pre {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-3) var(--space-4);
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text);
    overflow: auto;
    margin: 0;
  }
  .copy-btn {
    position: absolute;
    top: var(--space-2);
    right: var(--space-2);
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px 10px;
    font-size: 12px;
    cursor: pointer;
    transition:
      background 150ms ease-out,
      border-color 150ms ease-out;
  }
  .copy-btn:hover {
    background: var(--surface-2);
    border-color: color-mix(in srgb, var(--accent) 40%, var(--border));
  }
  .copy-btn.copied {
    background: var(--accent);
    color: #1a1a1f;
    border-color: var(--accent);
  }

  .path-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    max-width: 640px;
    margin-bottom: var(--space-2);
  }
  .path-row .path {
    flex: 1;
    min-width: 0;
  }

  .action {
    background: transparent;
    color: var(--text-dim);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px 10px;
    font-family: inherit;
    font-size: 12px;
    cursor: pointer;
    white-space: nowrap;
    transition:
      background 150ms ease-out,
      color 150ms ease-out,
      border-color 150ms ease-out;
  }
  .action:hover {
    background: var(--surface-2);
    color: var(--text);
    border-color: color-mix(in srgb, var(--accent) 40%, var(--border));
  }

  button.primary {
    background: var(--accent);
    color: #1a1a1f;
    border: none;
    border-radius: var(--radius-md);
    padding: var(--space-2) var(--space-4);
    font-family: inherit;
    font-size: 14px;
    font-weight: 500;
    cursor: pointer;
    transition:
      transform 200ms var(--ease-out-expo),
      filter 200ms var(--ease-out-expo);
  }
  button.primary:hover:not(:disabled) {
    filter: brightness(1.08);
  }
  button.primary:active:not(:disabled) {
    transform: scale(0.98);
  }
  button.primary:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
</style>
