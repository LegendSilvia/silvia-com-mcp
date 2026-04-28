<script lang="ts">
  import { settings, setSetting, setSettingDebounced } from '$lib/stores.svelte';
  import ToggleRow from '$lib/components/ToggleRow.svelte';
  import Slider from '$lib/components/Slider.svelte';
  import PositionPicker from '$lib/components/PositionPicker.svelte';
  import { invoke } from '@tauri-apps/api/core';

  let errorMsg = $state<string | null>(null);

  function showErr(label: string) {
    return (e: unknown) => {
      errorMsg = `${label}: ${e}`;
    };
  }

  async function togglePause(v: boolean) {
    try {
      await invoke('toggle_notifications_paused');
      if (settings.value) settings.value.notifications_paused = v;
    } catch (e) {
      showErr('Toggle pause')(e);
    }
  }
</script>

<h1>General</h1>
<p class="hint">Lifecycle, position, sound. Changes save instantly.</p>

{#if errorMsg}
  <div class="error" role="alert">
    {errorMsg}
    <button class="error-dismiss" onclick={() => (errorMsg = null)} aria-label="dismiss">×</button>
  </div>
{/if}

{#if settings.value}
  <div class="rows">
    <h2>Lifecycle</h2>
    <ToggleRow
      label="Start with Windows"
      sub="Run silvia-com-mcp at boot via the autostart plugin. Toggling this writes the Windows Run registry key on next launch."
      checked={settings.value.autostart}
      onchange={(v) => setSetting('autostart', v).catch(showErr('Save autostart'))}
    />
    <ToggleRow
      label="Start minimized to tray"
      sub="No window on launch — only the tray icon."
      checked={settings.value.start_minimized}
      onchange={(v) => setSetting('start_minimized', v).catch(showErr('Save start_minimized'))}
    />
    <ToggleRow
      label="Pause notifications"
      sub="Suppress overlays without unwiring the bridge. Mirrors the tray menu's Pause toggle. Bridge replies ok with paused:true so the agent doesn't retry."
      checked={settings.value.notifications_paused}
      onchange={togglePause}
    />

    <h2>Overlay</h2>
    <Slider
      label="Display duration"
      sub="How long the overlay stays visible after a Message arrives."
      min={1500}
      max={15000}
      step={250}
      value={settings.value.duration_ms}
      formatValue={(v) => `${(v / 1000).toFixed(2)}s`}
      oninput={(v) => setSettingDebounced('duration_ms', v)}
    />
    <PositionPicker
      label="Position on screen"
      value={settings.value.position}
      onchange={(v) => setSetting('position', v).catch(showErr('Save position'))}
    />
    <Slider
      label="Edge offset"
      sub="Distance from the screen edge."
      min={0}
      max={100}
      step={1}
      value={settings.value.edge_offset_px}
      formatValue={(v) => `${v}px`}
      oninput={(v) => setSettingDebounced('edge_offset_px', v)}
    />

    <h2>Sound</h2>
    <ToggleRow
      label="Sound effects enabled"
      sub="Master mute. Disables sticker-attached sounds and library overrides equally."
      checked={settings.value.sound_enabled}
      onchange={(v) => setSetting('sound_enabled', v).catch(showErr('Save sound_enabled'))}
    />
    <Slider
      label="Master sound volume"
      min={0}
      max={100}
      step={1}
      value={Math.round(settings.value.sound_master_volume * 100)}
      formatValue={(v) => `${v}%`}
      disabled={!settings.value.sound_enabled}
      oninput={(v) => setSettingDebounced('sound_master_volume', v / 100)}
    />
  </div>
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
    margin: var(--space-4) 0 var(--space-1);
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
    margin: 0;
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
</style>
