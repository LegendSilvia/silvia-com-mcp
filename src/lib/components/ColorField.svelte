<script lang="ts">
  let {
    label,
    sub = '',
    value,
    onchange,
    swatches = [],
  }: {
    label: string;
    sub?: string;
    value: string;
    onchange: (value: string) => void;
    swatches?: string[];
  } = $props();

  let hexInput = $state(value);

  // Sync the text input back to the prop when external changes (swatch click,
  // color picker) come in.
  $effect(() => {
    hexInput = value;
  });

  function tryCommitHex() {
    const v = hexInput.trim();
    if (/^#[0-9a-fA-F]{6}$/.test(v)) {
      onchange(v.toLowerCase());
    } else {
      hexInput = value;
    }
  }
</script>

<div class="row">
  <div class="text">
    <div class="label">{label}</div>
    {#if sub}<div class="sub">{sub}</div>{/if}
  </div>
  <div class="picker">
    <input
      type="color"
      {value}
      oninput={(e) => onchange((e.currentTarget as HTMLInputElement).value)}
      aria-label="{label} color picker"
    />
    <input
      type="text"
      class="hex"
      bind:value={hexInput}
      onblur={tryCommitHex}
      onkeydown={(e) => {
        if (e.key === 'Enter') {
          (e.currentTarget as HTMLInputElement).blur();
        } else if (e.key === 'Escape') {
          hexInput = value;
          (e.currentTarget as HTMLInputElement).blur();
        }
      }}
      aria-label="{label} hex value"
    />
    {#if swatches.length}
      <div class="swatches">
        {#each swatches as s}
          <button
            type="button"
            class="swatch"
            class:active={s.toLowerCase() === value.toLowerCase()}
            style:background={s}
            onclick={() => onchange(s)}
            title={s}
            aria-label={s}
          ></button>
        {/each}
      </div>
    {/if}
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
  .picker {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    flex-wrap: wrap;
  }
  input[type='color'] {
    width: 40px;
    height: 28px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 2px;
    background: var(--bg);
    cursor: pointer;
  }
  .hex {
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px 8px;
    font-family: var(--font-mono);
    font-size: 12px;
    width: 96px;
    outline: none;
    transition: border-color 150ms ease-out;
  }
  .hex:focus {
    border-color: var(--accent);
  }
  .swatches {
    display: flex;
    gap: 4px;
    margin-left: var(--space-2);
  }
  .swatch {
    width: 22px;
    height: 22px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    cursor: pointer;
    padding: 0;
    transition: transform 150ms var(--ease-out-expo);
  }
  .swatch:hover {
    transform: scale(1.1);
  }
  .swatch.active {
    box-shadow: 0 0 0 2px var(--bg), 0 0 0 4px var(--accent);
  }
</style>
