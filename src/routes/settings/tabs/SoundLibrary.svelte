<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';

  type Sound = {
    id: string;
    name: string;
    description: string | null;
    filePath: string;
    volume: number;
    createdAt: string;
  };

  type BatchAddResult = {
    added: Sound[];
    errors: string[];
  };

  type EditField = 'name' | 'description';

  let sounds = $state<Sound[]>([]);
  let loading = $state(true);
  let busy = $state(false);
  let editing = $state<{ id: string; field: EditField } | null>(null);
  let editValue = $state('');
  let confirmingDeleteId = $state<string | null>(null);
  let errorMsg = $state<string | null>(null);
  let infoMsg = $state<string | null>(null);
  let filter = $state('');

  // Per-row volume "pending" state for debounce — we don't want every tick of
  // the range slider to round-trip through SQLite.
  let volumeTimers = new Map<string, ReturnType<typeof setTimeout>>();

  let filtered = $derived(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return sounds;
    return sounds.filter(
      (s) =>
        s.name.toLowerCase().includes(q) ||
        (s.description ?? '').toLowerCase().includes(q),
    );
  });

  async function refresh() {
    try {
      sounds = await invoke<Sound[]>('list_library_sounds');
    } catch (e) {
      errorMsg = `Failed to list sounds: ${e}`;
    } finally {
      loading = false;
    }
  }

  async function addOne() {
    if (busy) return;
    try {
      busy = true;
      const path = await open({
        multiple: false,
        filters: [{ name: 'Sound', extensions: ['mp3', 'wav', 'ogg', 'flac'] }],
      });
      if (typeof path !== 'string') return;
      await invoke('add_library_sound', { sourcePath: path, description: null, volume: 0.7 });
      await refresh();
    } catch (e) {
      errorMsg = `Failed to add: ${e}`;
    } finally {
      busy = false;
    }
  }

  async function addBatch() {
    if (busy) return;
    try {
      busy = true;
      const picked = await open({
        multiple: true,
        filters: [{ name: 'Sound', extensions: ['mp3', 'wav', 'ogg', 'flac'] }],
      });
      // Tauri returns string | string[] | null depending on `multiple`.
      const paths: string[] = Array.isArray(picked)
        ? picked
        : typeof picked === 'string'
          ? [picked]
          : [];
      if (paths.length === 0) return;
      const result = await invoke<BatchAddResult>('add_library_sounds_batch', {
        sourcePaths: paths,
        volume: 0.7,
      });
      await refresh();
      if (result.errors.length > 0) {
        errorMsg = `Imported ${result.added.length}/${paths.length}. Errors: ${result.errors.join('; ')}`;
      } else {
        infoMsg = `Imported ${result.added.length} sound${result.added.length === 1 ? '' : 's'}.`;
        setTimeout(() => (infoMsg = null), 2500);
      }
    } catch (e) {
      errorMsg = `Failed to import: ${e}`;
    } finally {
      busy = false;
    }
  }

  function beginEdit(s: Sound, field: EditField) {
    editing = { id: s.id, field };
    editValue = field === 'name' ? s.name : (s.description ?? '');
  }

  function cancelEdit() {
    editing = null;
    editValue = '';
  }

  async function commitEdit() {
    if (editing == null) return;
    const { id, field } = editing;
    const value = editValue;
    editing = null;
    try {
      if (field === 'name') {
        if (!value.trim()) {
          await refresh();
          return;
        }
        await invoke('rename_library_sound', { id, name: value.trim() });
      } else {
        const trimmed = value.trim();
        await invoke('update_library_sound_description', {
          id,
          description: trimmed.length > 0 ? trimmed : null,
        });
      }
      await refresh();
    } catch (e) {
      errorMsg = `Save failed: ${e}`;
    }
  }

  async function play(s: Sound) {
    try {
      await invoke('preview_library_sound', { id: s.id });
    } catch (e) {
      errorMsg = `Play failed: ${e}`;
    }
  }

  function setVolumeDebounced(id: string, volume: number) {
    // Optimistic local update so the slider feels native.
    const idx = sounds.findIndex((s) => s.id === id);
    if (idx >= 0) sounds[idx] = { ...sounds[idx], volume };
    const existing = volumeTimers.get(id);
    if (existing) clearTimeout(existing);
    volumeTimers.set(
      id,
      setTimeout(async () => {
        try {
          await invoke('update_library_sound_volume', { id, volume });
        } catch (e) {
          errorMsg = `Volume save failed: ${e}`;
        }
      }, 250),
    );
  }

  async function confirmDelete() {
    if (confirmingDeleteId == null) return;
    const id = confirmingDeleteId;
    confirmingDeleteId = null;
    try {
      await invoke('delete_library_sound', { id });
      await refresh();
    } catch (e) {
      errorMsg = `Delete failed: ${e}`;
    }
  }

  onMount(refresh);
</script>

<div class="header">
  <div>
    <h1>Sound Library</h1>
    <p class="hint">
      Soundboard for the AI. Upload one or many effects, then describe each one — Claude
      picks by name in the <code>Message</code> tool's <code>sound</code> parameter
      based on these descriptions. Stickers can also reference any library sound as
      their default.
    </p>
  </div>
  <div class="header-actions">
    <button class="action" onclick={addOne} disabled={busy}>Add one…</button>
    <button class="primary" onclick={addBatch} disabled={busy}>
      {busy ? 'Working…' : 'Batch import…'}
    </button>
  </div>
</div>

{#if errorMsg}
  <div class="error" role="alert">
    {errorMsg}
    <button class="error-dismiss" onclick={() => (errorMsg = null)} aria-label="dismiss">×</button>
  </div>
{/if}

{#if infoMsg}
  <div class="info" role="status">{infoMsg}</div>
{/if}

{#if loading}
  <p class="loading">Loading…</p>
{:else if sounds.length === 0}
  <div class="empty">
    <p class="empty-title">No sounds yet.</p>
    <p class="empty-sub">
      Click "Batch import…" to drop in a folder of effects. WAV/MP3/OGG/FLAC supported.
    </p>
  </div>
{:else}
  <div class="filter-row">
    <input
      class="filter-input"
      type="search"
      placeholder="Filter by name or description…"
      bind:value={filter}
    />
    <span class="count">{filtered().length} / {sounds.length}</span>
  </div>

  <div class="list">
    {#each filtered() as s (s.id)}
      <div class="row">
        <button class="play" onclick={() => play(s)} aria-label="Play preview">▶</button>

        <div class="meta">
          {#if editing?.id === s.id && editing.field === 'name'}
            <input
              class="name-input"
              bind:value={editValue}
              onblur={commitEdit}
              onkeydown={(e) => {
                if (e.key === 'Enter') commitEdit();
                else if (e.key === 'Escape') cancelEdit();
              }}
              placeholder="name"
            />
          {:else}
            <button class="name" onclick={() => beginEdit(s, 'name')} title="Click to rename">
              {s.name}
            </button>
          {/if}

          {#if editing?.id === s.id && editing.field === 'description'}
            <textarea
              class="desc-input"
              bind:value={editValue}
              onblur={commitEdit}
              onkeydown={(e) => {
                if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
                  e.preventDefault();
                  commitEdit();
                } else if (e.key === 'Escape') {
                  cancelEdit();
                }
              }}
              placeholder="When should the agent pick this sound? (mood, situation)"
              rows="2"
            ></textarea>
          {:else}
            <button
              class="desc"
              class:placeholder={!s.description}
              onclick={() => beginEdit(s, 'description')}
              title="Click to edit"
            >
              {s.description ?? 'Describe when to use…'}
            </button>
          {/if}
        </div>

        <label class="vol">
          <input
            type="range"
            min="0"
            max="100"
            step="1"
            value={Math.round(s.volume * 100)}
            oninput={(e) =>
              setVolumeDebounced(s.id, +(e.currentTarget as HTMLInputElement).value / 100)}
            aria-label="Volume"
          />
          <span class="vol-readout">{Math.round(s.volume * 100)}%</span>
        </label>

        <button class="action danger" onclick={() => (confirmingDeleteId = s.id)}>Delete</button>
      </div>
    {/each}
  </div>
{/if}

{#if confirmingDeleteId}
  <div class="modal-backdrop" onclick={() => (confirmingDeleteId = null)} role="presentation">
    <div
      class="modal"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === 'Escape' && (confirmingDeleteId = null)}
      role="dialog"
      aria-modal="true"
      tabindex="-1"
    >
      <h2>Delete sound?</h2>
      <p>
        The audio file will be removed from disk, and any sticker that uses it as a default
        will lose the link (the sticker stays). This can't be undone.
      </p>
      <div class="modal-actions">
        <button class="action" onclick={() => (confirmingDeleteId = null)}>Cancel</button>
        <button class="action danger" onclick={confirmDelete}>Delete</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-4);
    margin-bottom: var(--space-5);
  }
  .header-actions {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }
  h1 {
    font-family: var(--font-display);
    font-size: 32px;
    font-weight: 400;
    margin: 0 0 var(--space-1);
    color: var(--text);
  }
  .hint {
    color: var(--text-dim);
    margin: 0;
    font-size: 13px;
    max-width: 600px;
  }
  code {
    font-family: var(--font-mono);
    font-size: 12px;
    background: var(--surface-2);
    padding: 1px 6px;
    border-radius: var(--radius-sm);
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
    white-space: nowrap;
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

  .error,
  .info {
    border-radius: var(--radius-md);
    padding: var(--space-2) var(--space-3);
    margin-bottom: var(--space-3);
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-3);
    font-size: 13px;
  }
  .error {
    background: color-mix(in srgb, #f04438 16%, var(--surface));
    border: 1px solid color-mix(in srgb, #f04438 35%, transparent);
    color: var(--text);
  }
  .info {
    background: color-mix(in srgb, var(--accent) 14%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
    color: var(--text);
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

  .loading {
    color: var(--text-dim);
  }
  .empty {
    border: 1px dashed var(--border);
    border-radius: var(--radius-lg);
    padding: var(--space-8) var(--space-5);
    text-align: center;
  }
  .empty-title {
    font-family: var(--font-display);
    font-size: 22px;
    color: var(--text);
    margin: 0 0 var(--space-2);
  }
  .empty-sub {
    color: var(--text-dim);
    margin: 0;
  }

  .filter-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-bottom: var(--space-3);
  }
  .filter-input {
    flex: 1;
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-2) var(--space-3);
    font-family: inherit;
    font-size: 13px;
    outline: none;
    transition: border-color 150ms ease-out;
  }
  .filter-input:focus {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
  }
  .count {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-dim);
    white-space: nowrap;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .row {
    display: grid;
    grid-template-columns: auto 1fr 220px auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    transition: border-color 200ms var(--ease-out-expo);
  }
  .row:hover {
    border-color: color-mix(in srgb, var(--accent) 30%, var(--border));
  }

  .play {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--accent);
    color: #1a1a1f;
    border: none;
    font-size: 14px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: transform 200ms var(--ease-out-expo), filter 200ms var(--ease-out-expo);
  }
  .play:hover {
    filter: brightness(1.1);
  }
  .play:active {
    transform: scale(0.92);
  }

  .meta {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .name {
    background: transparent;
    color: var(--text);
    border: 1px solid transparent;
    text-align: left;
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    cursor: text;
    font-family: inherit;
    font-size: 14px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: border-color 150ms ease-out, background 150ms ease-out;
  }
  .name:hover {
    border-color: var(--border);
    background: var(--surface-2);
  }
  .desc {
    background: transparent;
    color: var(--text-dim);
    border: 1px solid transparent;
    text-align: left;
    padding: 2px 6px;
    border-radius: var(--radius-sm);
    cursor: text;
    font-family: inherit;
    font-size: 12px;
    line-height: 1.4;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: border-color 150ms ease-out, background 150ms ease-out, color 150ms ease-out;
  }
  .desc:hover {
    border-color: var(--border);
    background: var(--surface-2);
    color: var(--text);
  }
  .desc.placeholder {
    font-style: italic;
    opacity: 0.65;
  }
  .name-input,
  .desc-input {
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--accent);
    border-radius: var(--radius-sm);
    padding: 2px 6px;
    font-family: inherit;
    font-size: 13px;
    outline: none;
    resize: vertical;
  }

  .vol {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .vol input[type='range'] {
    flex: 1;
    accent-color: var(--accent);
  }
  .vol-readout {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-dim);
    width: 36px;
    text-align: right;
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
  .action.danger:hover {
    color: #f87171;
    border-color: color-mix(in srgb, #f04438 40%, var(--border));
  }
  .action:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  /* Modal */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
    backdrop-filter: blur(2px);
  }
  .modal {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: var(--space-5);
    max-width: 420px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.4);
  }
  .modal h2 {
    font-family: var(--font-display);
    font-size: 22px;
    font-weight: 400;
    margin: 0 0 var(--space-2);
    color: var(--text);
  }
  .modal p {
    color: var(--text-dim);
    margin: 0 0 var(--space-4);
    font-size: 13px;
    line-height: 1.5;
  }
  .modal-actions {
    display: flex;
    gap: var(--space-2);
    justify-content: flex-end;
  }
  .modal-actions .action {
    font-size: 13px;
    padding: var(--space-2) var(--space-3);
  }
</style>
