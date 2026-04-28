<script lang="ts">
  import type { Position } from '$lib/stores.svelte';

  let {
    label,
    sub = '',
    value,
    onchange,
  }: {
    label: string;
    sub?: string;
    value: Position;
    onchange: (v: Position) => void;
  } = $props();

  const positions: Position[] = ['top-left', 'top-right', 'bottom-left', 'bottom-right'];
</script>

<div class="row">
  <div class="text">
    <div class="label">{label}</div>
    {#if sub}<div class="sub">{sub}</div>{/if}
  </div>
  <div class="grid" role="radiogroup">
    {#each positions as p}
      <button
        type="button"
        class="cell"
        class:active={value === p}
        data-pos={p}
        onclick={() => onchange(p)}
        role="radio"
        aria-checked={value === p}
        aria-label={p}
        title={p}
      >
        <span class="dot"></span>
      </button>
    {/each}
  </div>
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: 1fr 1.6fr;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-3) var(--space-4);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .label {
    color: var(--text);
    font-size: 14px;
  }
  .sub {
    color: var(--text-dim);
    font-size: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    grid-template-rows: 1fr 1fr;
    gap: 4px;
    width: 96px;
    height: 96px;
    background: var(--surface-2);
    border-radius: var(--radius-sm);
    padding: 4px;
  }
  .cell {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    cursor: pointer;
    position: relative;
    padding: 0;
    transition:
      border-color 150ms var(--ease-out-expo),
      background 150ms var(--ease-out-expo);
  }
  .cell:hover {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
  }
  .cell.active {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .dot {
    position: absolute;
    width: 8px;
    height: 8px;
    background: var(--text-dim);
    border-radius: 50%;
    pointer-events: none;
    transition: background 150ms var(--ease-out-expo);
  }
  .cell.active .dot {
    background: var(--accent);
  }
  .cell[data-pos='top-left'] .dot {
    top: 6px;
    left: 6px;
  }
  .cell[data-pos='top-right'] .dot {
    top: 6px;
    right: 6px;
  }
  .cell[data-pos='bottom-left'] .dot {
    bottom: 6px;
    left: 6px;
  }
  .cell[data-pos='bottom-right'] .dot {
    bottom: 6px;
    right: 6px;
  }
</style>
