<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { settings, setSetting, setSettingDebounced } from '$lib/stores.svelte';
  import Slider from '$lib/components/Slider.svelte';
  import ColorField from '$lib/components/ColorField.svelte';

  let errorMsg = $state<string | null>(null);

  type ThemeChoice = { id: string; name: string; sub: string };
  const themes: ThemeChoice[] = [
    { id: 'silvia-dark', name: 'Silvia Dark', sub: 'Warm gold on near-black.' },
    { id: 'silvia-light', name: 'Silvia Light', sub: 'Cream paper, deep accent.' },
    { id: 'claude-warm', name: 'Claude Warm', sub: 'Tan + clay — Anthropic palette.' },
  ];

  const accentSwatches = ['#c8a96a', '#cc785c', '#a07c3a', '#7c9ed4', '#9d7ad5', '#e09b6f'];

  function showErr(label: string) {
    return (e: unknown) => {
      errorMsg = `${label}: ${e}`;
    };
  }

  async function preview() {
    try {
      await invoke('preview_overlay');
    } catch (e) {
      errorMsg = `Preview failed: ${e}`;
    }
  }
</script>

<h1>Appearance</h1>
<p class="hint">Theme, colors, scale. Live preview at the bottom.</p>

{#if errorMsg}
  <div class="error" role="alert">
    {errorMsg}
    <button class="error-dismiss" onclick={() => (errorMsg = null)} aria-label="dismiss">×</button>
  </div>
{/if}

{#if settings.value}
  <h2>Theme</h2>
  <div class="theme-grid">
    {#each themes as t}
      <button
        type="button"
        class="theme-card"
        class:active={settings.value.theme === t.id}
        onclick={() => setSetting('theme', t.id).catch(showErr('Set theme'))}
        aria-pressed={settings.value.theme === t.id}
      >
        <div class="theme-preview" data-theme-preview={t.id}>
          <div class="theme-preview-bubble">Aa</div>
        </div>
        <div class="theme-name">{t.name}</div>
        <div class="theme-sub">{t.sub}</div>
      </button>
    {/each}
  </div>

  <h2>Colors</h2>
  <div class="rows">
    <ColorField
      label="Accent"
      sub="Highlights, badges, focus states."
      value={settings.value.accent_color}
      swatches={accentSwatches}
      onchange={(v) => setSetting('accent_color', v).catch(showErr('Set accent'))}
    />
    <ColorField
      label="Bubble background"
      value={settings.value.bubble_bg}
      onchange={(v) => setSetting('bubble_bg', v).catch(showErr('Set bubble bg'))}
    />
    <ColorField
      label="Bubble text"
      value={settings.value.bubble_text}
      onchange={(v) => setSetting('bubble_text', v).catch(showErr('Set bubble text'))}
    />
  </div>

  <h2>Scale</h2>
  <div class="rows">
    <Slider
      label="UI scale"
      sub="Affects sticker bounding box + spacing in the overlay."
      min={0.75}
      max={1.5}
      step={0.05}
      value={settings.value.ui_scale}
      formatValue={(v) => v.toFixed(2) + '×'}
      oninput={(v) => setSettingDebounced('ui_scale', v)}
    />
    <Slider
      label="Sticker scale"
      sub="Multiplier just for the sticker image. Layered on top of UI scale — set to 0.6× for tiny chibi, 2× for hero-size."
      min={0.5}
      max={2.5}
      step={0.05}
      value={settings.value.sticker_scale}
      formatValue={(v) => v.toFixed(2) + '×'}
      oninput={(v) => setSettingDebounced('sticker_scale', v)}
    />
    <Slider
      label="Text scale"
      sub="Bubble text size."
      min={0.75}
      max={1.5}
      step={0.05}
      value={settings.value.text_scale}
      formatValue={(v) => v.toFixed(2) + '×'}
      oninput={(v) => setSettingDebounced('text_scale', v)}
    />
  </div>

  <h2>Live preview</h2>
  <div class="preview-stage">
    <div class="preview-bubble">
      <p>Hello! This is your bubble — {settings.value.theme}, {settings.value.accent_color}.</p>
    </div>
  </div>
  <button class="primary" onclick={preview}>Show real overlay</button>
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
  h2:first-of-type {
    margin-top: 0;
  }
  .hint {
    color: var(--text-dim);
    margin: 0 0 var(--space-5);
    font-size: 13px;
  }
  .loading {
    color: var(--text-dim);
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
  .rows {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    max-width: 640px;
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(160px, 1fr));
    gap: var(--space-3);
    max-width: 640px;
    margin-bottom: var(--space-2);
  }
  .theme-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    cursor: pointer;
    text-align: left;
    font-family: inherit;
    transition:
      border-color 200ms var(--ease-out-expo),
      background 200ms var(--ease-out-expo);
  }
  .theme-card:hover {
    border-color: color-mix(in srgb, var(--accent) 30%, var(--border));
  }
  .theme-card.active {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  /* Static theme previews — use literal colors so the user's customizations
     don't bleed into the comparison cards. */
  .theme-preview {
    border-radius: var(--radius-sm);
    margin-bottom: var(--space-2);
    padding: var(--space-3);
    aspect-ratio: 16 / 9;
    display: flex;
    align-items: flex-end;
    justify-content: flex-end;
  }
  .theme-preview[data-theme-preview='silvia-dark'] {
    background: #0e0e12;
  }
  .theme-preview[data-theme-preview='silvia-light'] {
    background: #faf7f2;
  }
  .theme-preview[data-theme-preview='claude-warm'] {
    background: #f5f0e6;
  }
  .theme-preview-bubble {
    border-radius: var(--radius-sm);
    padding: 6px 10px;
    font-size: 12px;
    font-family: var(--font-display);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.2);
  }
  .theme-preview[data-theme-preview='silvia-dark'] .theme-preview-bubble {
    background: #1a1a1f;
    color: #f4ece0;
    border: 1px solid #c8a96a33;
  }
  .theme-preview[data-theme-preview='silvia-light'] .theme-preview-bubble {
    background: #ffffff;
    color: #1a1a1f;
    border: 1px solid #a07c3a33;
  }
  .theme-preview[data-theme-preview='claude-warm'] .theme-preview-bubble {
    background: #fbf6ec;
    color: #2b1f12;
    border: 1px solid #cc785c33;
  }

  .theme-name {
    color: var(--text);
    font-size: 14px;
    font-weight: 500;
    margin-bottom: 2px;
  }
  .theme-sub {
    color: var(--text-dim);
    font-size: 11px;
    line-height: 1.3;
  }

  .preview-stage {
    background: linear-gradient(135deg, var(--surface) 0%, var(--surface-2) 100%);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: var(--space-6);
    margin-bottom: var(--space-3);
    display: flex;
    align-items: flex-end;
    justify-content: flex-end;
    min-height: 140px;
    max-width: 640px;
  }
  .preview-bubble {
    background: var(--bubble-bg);
    color: var(--bubble-text);
    border-radius: var(--radius-lg);
    padding: 14px 18px;
    font-family: var(--font-body);
    font-size: calc(14px * var(--text-scale));
    line-height: 1.45;
    max-width: 280px;
    box-shadow:
      0 1px 0 rgba(255, 255, 255, 0.04) inset,
      0 12px 32px rgba(0, 0, 0, 0.32),
      0 2px 8px rgba(0, 0, 0, 0.18);
    border: 1px solid color-mix(in srgb, var(--accent) 18%, transparent);
  }
  .preview-bubble p {
    margin: 0;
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
  button.primary:hover {
    filter: brightness(1.08);
  }
  button.primary:active {
    transform: scale(0.98);
  }
</style>
