import { invoke } from '@tauri-apps/api/core';

export type Position = 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';

export type Settings = {
  theme: string;
  accent_color: string;
  bubble_bg: string;
  bubble_text: string;
  text_scale: number;
  ui_scale: number;
  sticker_scale: number;
  duration_ms: number;
  position: Position;
  edge_offset_px: number;
  start_minimized: boolean;
  autostart: boolean;
  default_sticker_id: string | null;
  sound_master_volume: number;
  sound_enabled: boolean;
  notifications_paused: boolean;
};

// Single source of truth for settings UI. Components read `settings.value`
// (reactive via Svelte 5 deep proxy) and write via setSetting / setSettingDebounced.
export const settings = $state<{ value: Settings | null }>({ value: null });

const debounceTimers = new Map<string, ReturnType<typeof setTimeout>>();

export async function loadSettings(): Promise<void> {
  settings.value = await invoke<Settings>('get_settings');
  applyToRoot();
}

export async function setSetting<K extends keyof Settings>(
  key: K,
  value: Settings[K],
): Promise<void> {
  if (settings.value) {
    (settings.value as Settings)[key] = value;
  }
  applyToRoot();
  await invoke('update_setting', { key, value });
}

// §16 trap #6: never `bind:value` directly to a slider — debounce 250ms or
// dragging hits SQLite ~100x.
export function setSettingDebounced<K extends keyof Settings>(
  key: K,
  value: Settings[K],
  ms = 250,
): void {
  if (settings.value) {
    (settings.value as Settings)[key] = value;
  }
  applyToRoot();
  const existing = debounceTimers.get(key as string);
  if (existing) clearTimeout(existing);
  debounceTimers.set(
    key as string,
    setTimeout(() => {
      void invoke('update_setting', { key, value });
    }, ms),
  );
}

// Mirror theme + custom colors + scales onto <html>. Components rely on
// `var(--accent)` etc. so this update flows everywhere automatically.
function applyToRoot(): void {
  const s = settings.value;
  if (!s) return;
  const root = document.documentElement;
  root.setAttribute('data-theme', s.theme);
  root.style.setProperty('--accent', s.accent_color);
  root.style.setProperty('--accent-soft', s.accent_color + '33');
  root.style.setProperty('--bubble-bg', s.bubble_bg);
  root.style.setProperty('--bubble-text', s.bubble_text);
  root.style.setProperty('--text-scale', String(s.text_scale));
  root.style.setProperty('--ui-scale', String(s.ui_scale));
  root.style.setProperty('--sticker-scale', String(s.sticker_scale));
}
