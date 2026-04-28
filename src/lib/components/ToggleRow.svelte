<script lang="ts">
  let {
    label,
    sub = '',
    checked,
    disabled = false,
    onchange,
  }: {
    label: string;
    sub?: string;
    checked: boolean;
    disabled?: boolean;
    onchange: (value: boolean) => void;
  } = $props();
</script>

<label class="row" class:disabled>
  <input
    type="checkbox"
    {checked}
    {disabled}
    onchange={(e) => onchange((e.currentTarget as HTMLInputElement).checked)}
  />
  <div class="text">
    <div class="label">{label}</div>
    {#if sub}<div class="sub">{sub}</div>{/if}
  </div>
</label>

<style>
  .row {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-3) var(--space-4);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    cursor: pointer;
    transition: opacity 200ms var(--ease-out-expo), border-color 200ms var(--ease-out-expo);
  }
  .row:hover:not(.disabled) {
    border-color: color-mix(in srgb, var(--accent) 30%, var(--border));
  }
  .row.disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  input[type='checkbox'] {
    accent-color: var(--accent);
    width: 18px;
    height: 18px;
    cursor: inherit;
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
</style>
