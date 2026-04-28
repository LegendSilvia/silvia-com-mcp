<script lang="ts">
  let {
    label,
    sub = '',
    min,
    max,
    step = 1,
    value,
    formatValue = (v: number) => String(v),
    disabled = false,
    oninput,
  }: {
    label: string;
    sub?: string;
    min: number;
    max: number;
    step?: number;
    value: number;
    formatValue?: (v: number) => string;
    disabled?: boolean;
    oninput: (value: number) => void;
  } = $props();
</script>

<div class="row" class:disabled>
  <div class="text">
    <div class="label">{label}</div>
    {#if sub}<div class="sub">{sub}</div>{/if}
  </div>
  <input
    type="range"
    {min}
    {max}
    {step}
    {value}
    {disabled}
    oninput={(e) => oninput(+(e.currentTarget as HTMLInputElement).value)}
  />
  <span class="readout">{formatValue(value)}</span>
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: 1fr 1.6fr auto;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-3) var(--space-4);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    transition: opacity 200ms var(--ease-out-expo);
  }
  .row.disabled {
    opacity: 0.5;
  }
  input[type='range'] {
    accent-color: var(--accent);
    min-width: 0;
    width: 100%;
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
  .readout {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text);
    min-width: 56px;
    text-align: right;
  }
</style>
