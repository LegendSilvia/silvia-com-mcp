<script lang="ts">
  import General from './tabs/General.svelte';
  import Stickers from './tabs/Stickers.svelte';
  import SoundLibrary from './tabs/SoundLibrary.svelte';
  import Appearance from './tabs/Appearance.svelte';
  import McpConfig from './tabs/McpConfig.svelte';

  type TabKey = 'general' | 'stickers' | 'sounds' | 'appearance' | 'mcp';

  const tabs: { key: TabKey; label: string }[] = [
    { key: 'general', label: 'General' },
    { key: 'stickers', label: 'Stickers' },
    { key: 'sounds', label: 'Sound Library' },
    { key: 'appearance', label: 'Appearance' },
    { key: 'mcp', label: 'MCP Config' },
  ];

  let active: TabKey = $state('general');

  // Keyboard nav: arrow keys cycle the rail when focused (Phase 11 polish).
  function onRailKey(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const idx = tabs.findIndex((t) => t.key === active);
    const next = e.key === 'ArrowDown' ? (idx + 1) % tabs.length : (idx - 1 + tabs.length) % tabs.length;
    active = tabs[next].key;
  }
</script>

<div class="shell">
  <aside class="rail">
    <div class="brand">
      <span class="brand-name">Silvia</span>
      <span class="brand-sub">com-mcp</span>
    </div>
    <nav>
      {#each tabs as tab (tab.key)}
        <button
          type="button"
          class="rail-btn"
          class:active={active === tab.key}
          aria-current={active === tab.key ? 'page' : undefined}
          onclick={() => (active = tab.key)}
          onkeydown={onRailKey}
        >
          {tab.label}
        </button>
      {/each}
    </nav>
  </aside>

  <main class="pane">
    {#if active === 'general'}
      <General />
    {:else if active === 'stickers'}
      <Stickers />
    {:else if active === 'sounds'}
      <SoundLibrary />
    {:else if active === 'appearance'}
      <Appearance />
    {:else if active === 'mcp'}
      <McpConfig />
    {/if}
  </main>
</div>

<style>
  :global(html, body) {
    height: 100%;
    background: var(--bg);
    color: var(--text);
  }

  .shell {
    display: grid;
    grid-template-columns: 220px 1fr;
    height: 100vh;
    background: var(--bg);
  }

  .rail {
    background: var(--surface);
    border-right: 1px solid var(--border);
    padding: var(--space-5) var(--space-3);
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .brand {
    padding: 0 var(--space-3);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .brand-name {
    font-family: var(--font-display);
    font-size: 26px;
    font-weight: 500;
    color: var(--accent);
    letter-spacing: 0.01em;
    line-height: 1;
  }

  .brand-sub {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-dim);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rail-btn {
    background: transparent;
    border: none;
    color: var(--text-dim);
    text-align: left;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    cursor: pointer;
    font-family: inherit;
    font-size: 14px;
    transition:
      background-color 200ms var(--ease-out-expo),
      color 200ms var(--ease-out-expo),
      transform 200ms var(--ease-out-expo);
  }

  .rail-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .rail-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .rail-btn.active {
    background: var(--accent-soft);
    color: var(--text);
  }

  .pane {
    overflow: auto;
    padding: var(--space-6);
  }
</style>
