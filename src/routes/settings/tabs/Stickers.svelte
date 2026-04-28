<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke, convertFileSrc } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';

  type Sticker = {
    id: string;
    name: string;
    description: string | null;
    filePath: string;
    soundId: string | null;
    isDefault: boolean;
    sortOrder: number;
    createdAt: string;
  };

  type LibrarySound = {
    id: string;
    name: string;
    description: string | null;
    filePath: string;
    volume: number;
    createdAt: string;
  };

  type EditField = 'name' | 'description';

  let stickers = $state<Sticker[]>([]);
  let library = $state<LibrarySound[]>([]);
  let loading = $state(true);
  let busy = $state(false);
  let editing = $state<{ id: string; field: EditField } | null>(null);
  let editValue = $state('');
  let confirmingDeleteId = $state<string | null>(null);
  let errorMsg = $state<string | null>(null);
  // The sticker we're currently picking a library sound for. Null when no
  // dialog is open. `null` for the inner field signals "pick" mode; a string
  // means a sound is selected and confirm is pending.
  let attachingForId = $state<string | null>(null);
  let attachQuery = $state('');

  let draggingId = $state<string | null>(null);
  let dragOverId = $state<string | null>(null);

  let filteredLibrary = $derived(() => {
    const q = attachQuery.trim().toLowerCase();
    if (!q) return library;
    return library.filter(
      (s) =>
        s.name.toLowerCase().includes(q) ||
        (s.description ?? '').toLowerCase().includes(q),
    );
  });

  function nameOfSound(id: string | null): string | null {
    if (!id) return null;
    return library.find((s) => s.id === id)?.name ?? null;
  }

  async function refresh() {
    try {
      const [s, l] = await Promise.all([
        invoke<Sticker[]>('list_stickers'),
        invoke<LibrarySound[]>('list_library_sounds'),
      ]);
      stickers = s;
      library = l;
    } catch (e) {
      errorMsg = `Failed to load: ${e}`;
    } finally {
      loading = false;
    }
  }

  async function add() {
    if (busy) return;
    try {
      busy = true;
      const path = await open({
        multiple: false,
        filters: [{ name: 'Image', extensions: ['png', 'webp', 'jpg', 'jpeg', 'gif'] }],
      });
      if (typeof path !== 'string') return;
      await invoke('add_sticker', { sourcePath: path, description: null });
      await refresh();
    } catch (e) {
      errorMsg = `Failed to add: ${e}`;
    } finally {
      busy = false;
    }
  }

  function beginEdit(s: Sticker, field: EditField) {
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
        await invoke('rename_sticker', { id, name: value.trim() });
      } else {
        const trimmed = value.trim();
        await invoke('update_sticker_description', {
          id,
          description: trimmed.length > 0 ? trimmed : null,
        });
      }
      await refresh();
    } catch (e) {
      errorMsg = `Save failed: ${e}`;
    }
  }

  async function confirmDelete() {
    if (confirmingDeleteId == null) return;
    const id = confirmingDeleteId;
    confirmingDeleteId = null;
    try {
      await invoke('delete_sticker', { id });
      await refresh();
    } catch (e) {
      errorMsg = `Delete failed: ${e}`;
    }
  }

  async function setDefault(id: string) {
    try {
      await invoke('set_default_sticker', { id });
      await refresh();
    } catch (e) {
      errorMsg = `Set default failed: ${e}`;
    }
  }

  function openAttachPicker(id: string) {
    attachingForId = id;
    attachQuery = '';
  }

  async function attachSound(soundId: string) {
    if (attachingForId == null) return;
    const stickerId = attachingForId;
    attachingForId = null;
    try {
      await invoke('attach_library_sound', { stickerId, soundId });
      await refresh();
    } catch (e) {
      errorMsg = `Attach sound failed: ${e}`;
    }
  }

  async function detachSound(stickerId: string) {
    try {
      await invoke('detach_sound', { stickerId });
      await refresh();
    } catch (e) {
      errorMsg = `Detach sound failed: ${e}`;
    }
  }

  async function previewSound(soundId: string) {
    try {
      await invoke('preview_library_sound', { id: soundId });
    } catch (e) {
      errorMsg = `Preview failed: ${e}`;
    }
  }

  function onDragStart(e: DragEvent, id: string) {
    draggingId = id;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = 'move';
      // Required on some browsers to actually initiate a drag.
      e.dataTransfer.setData('text/plain', id);
    }
  }

  function onDragOver(e: DragEvent, id: string) {
    e.preventDefault();
    dragOverId = id;
  }

  function onDragLeave(id: string) {
    if (dragOverId === id) dragOverId = null;
  }

  async function onDrop(e: DragEvent, targetId: string) {
    e.preventDefault();
    dragOverId = null;
    if (!draggingId || draggingId === targetId) {
      draggingId = null;
      return;
    }
    const ids = stickers.map((s) => s.id);
    const fromIdx = ids.indexOf(draggingId);
    const toIdx = ids.indexOf(targetId);
    draggingId = null;
    if (fromIdx === -1 || toIdx === -1) return;
    const [moved] = ids.splice(fromIdx, 1);
    ids.splice(toIdx, 0, moved);
    try {
      await invoke('reorder_stickers', { ids });
      await refresh();
    } catch (e) {
      errorMsg = `Reorder failed: ${e}`;
    }
  }

  function onDragEnd() {
    draggingId = null;
    dragOverId = null;
  }

  onMount(refresh);
</script>

<div class="header">
  <div>
    <h1>Stickers</h1>
    <p class="hint">
      Add a PNG/WebP/JPG/GIF, then describe when the agent should use it (emotion, intent).
      Drag cards by their thumbnail to reorder. Each sticker can reference one sound from
      the Sound Library as its default playback.
    </p>
  </div>
  <button class="primary" onclick={add} disabled={busy}>
    {busy ? 'Working…' : 'Add sticker'}
  </button>
</div>

{#if errorMsg}
  <div class="error" role="alert">
    {errorMsg}
    <button class="error-dismiss" onclick={() => (errorMsg = null)} aria-label="dismiss">×</button>
  </div>
{/if}

{#if loading}
  <p class="loading">Loading…</p>
{:else if stickers.length === 0}
  <div class="empty">
    <p class="empty-title">No stickers yet.</p>
    <p class="empty-sub">Click "Add sticker" above to import your first one.</p>
  </div>
{:else}
  <div class="grid">
    {#each stickers as sticker (sticker.id)}
      <div
        class="card"
        class:default={sticker.isDefault}
        class:dragging={draggingId === sticker.id}
        class:drag-over={dragOverId === sticker.id && draggingId !== sticker.id}
        draggable="true"
        ondragstart={(e) => onDragStart(e, sticker.id)}
        ondragover={(e) => onDragOver(e, sticker.id)}
        ondragleave={() => onDragLeave(sticker.id)}
        ondrop={(e) => onDrop(e, sticker.id)}
        ondragend={onDragEnd}
        role="listitem"
      >
        {#if sticker.isDefault}
          <span class="badge" title="Default sticker">★</span>
        {/if}
        {#if sticker.soundId}
          <span class="sound-badge" title="Sound: {nameOfSound(sticker.soundId) ?? 'unknown'}">♪</span>
        {/if}
        <div class="thumb-wrap">
          <img class="thumb" src={convertFileSrc(sticker.filePath)} alt="" draggable="false" />
        </div>

        {#if editing?.id === sticker.id && editing.field === 'name'}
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
          <button class="name" onclick={() => beginEdit(sticker, 'name')} title="Click to rename">
            {sticker.name}
          </button>
        {/if}

        {#if editing?.id === sticker.id && editing.field === 'description'}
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
            placeholder="When should the agent use this? (emotion, intent)"
            rows="2"
          ></textarea>
        {:else}
          <button
            class="desc"
            class:placeholder={!sticker.description}
            onclick={() => beginEdit(sticker, 'description')}
            title="Click to edit"
          >
            {sticker.description ?? 'Describe when to use…'}
          </button>
        {/if}

        {#if sticker.soundId}
          <div class="sound-pill" title="Default sound">
            <span class="sound-pill-icon">♪</span>
            <span class="sound-pill-name">{nameOfSound(sticker.soundId) ?? '(missing)'}</span>
          </div>
        {/if}

        <div class="actions">
          {#if !sticker.isDefault}
            <button class="action" onclick={() => setDefault(sticker.id)}>Set default</button>
          {/if}
          <button class="action" onclick={() => openAttachPicker(sticker.id)}>
            {sticker.soundId ? 'Change sound' : 'Pick sound'}
          </button>
          {#if sticker.soundId}
            <button class="action" onclick={() => detachSound(sticker.id)}>Remove sound</button>
          {/if}
          <button class="action danger" onclick={() => (confirmingDeleteId = sticker.id)}>
            Delete
          </button>
        </div>
      </div>
    {/each}
  </div>
{/if}

{#if attachingForId}
  <div class="modal-backdrop" onclick={() => (attachingForId = null)} role="presentation">
    <div
      class="modal modal-wide"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === 'Escape' && (attachingForId = null)}
      role="dialog"
      aria-modal="true"
      tabindex="-1"
    >
      <h2>Pick a sound</h2>
      {#if library.length === 0}
        <p>
          Your sound library is empty. Open the <strong>Sound Library</strong> tab and import
          some effects first.
        </p>
        <div class="modal-actions">
          <button class="action" onclick={() => (attachingForId = null)}>Close</button>
        </div>
      {:else}
        <input
          class="search"
          type="search"
          placeholder="Search by name or description…"
          bind:value={attachQuery}
        />
        <div class="library-list">
          {#each filteredLibrary() as s (s.id)}
            <div class="library-row">
              <button
                class="play-mini"
                onclick={() => previewSound(s.id)}
                aria-label="Play preview"
              >▶</button>
              <div class="library-meta">
                <div class="library-name">{s.name}</div>
                {#if s.description}
                  <div class="library-desc">{s.description}</div>
                {/if}
              </div>
              <button class="action primary-action" onclick={() => attachSound(s.id)}>Pick</button>
            </div>
          {/each}
          {#if filteredLibrary().length === 0}
            <p class="empty-search">No matches.</p>
          {/if}
        </div>
        <div class="modal-actions">
          <button class="action" onclick={() => (attachingForId = null)}>Cancel</button>
        </div>
      {/if}
    </div>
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
      <h2>Delete sticker?</h2>
      <p>The image file will also be removed from disk. This can't be undone.</p>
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
    max-width: 560px;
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

  .loading {
    color: var(--text-dim);
    margin: 0;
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

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: var(--space-3);
  }

  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    position: relative;
    transition:
      transform 200ms var(--ease-out-expo),
      border-color 200ms var(--ease-out-expo),
      background 200ms var(--ease-out-expo);
    cursor: grab;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .card:active {
    cursor: grabbing;
  }
  .card:hover {
    border-color: color-mix(in srgb, var(--accent) 30%, var(--border));
  }
  .card.dragging {
    opacity: 0.4;
  }
  .card.drag-over {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .card.default {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
  }

  .badge {
    position: absolute;
    top: var(--space-2);
    right: var(--space-2);
    background: var(--accent);
    color: #1a1a1f;
    width: 22px;
    height: 22px;
    border-radius: var(--radius-pill);
    font-size: 13px;
    line-height: 22px;
    text-align: center;
    font-weight: 600;
    z-index: 1;
  }
  .sound-badge {
    position: absolute;
    top: var(--space-2);
    left: var(--space-2);
    background: var(--surface-2);
    color: var(--accent);
    width: 22px;
    height: 22px;
    border-radius: var(--radius-pill);
    font-size: 13px;
    line-height: 22px;
    text-align: center;
    z-index: 1;
    border: 1px solid color-mix(in srgb, var(--accent) 30%, var(--border));
  }

  .thumb-wrap {
    background: var(--surface-2);
    border-radius: var(--radius-sm);
    aspect-ratio: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    padding: var(--space-2);
  }
  .thumb {
    max-width: 96px;
    max-height: 96px;
    object-fit: contain;
    user-select: none;
    pointer-events: none;
  }

  .name {
    background: transparent;
    color: var(--text);
    border: 1px solid transparent;
    text-align: center;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    cursor: text;
    font-family: inherit;
    font-size: 13px;
    font-weight: 500;
    width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: border-color 150ms ease-out, background 150ms ease-out;
  }
  .name:hover {
    border-color: var(--border);
    background: var(--surface-2);
  }

  .name-input,
  .desc-input {
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--accent);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-2);
    font-family: inherit;
    font-size: 13px;
    width: 100%;
    outline: none;
    resize: vertical;
  }
  .name-input {
    text-align: center;
  }
  .desc-input {
    line-height: 1.45;
    min-height: 48px;
  }

  .desc {
    background: transparent;
    color: var(--text-dim);
    border: 1px solid transparent;
    text-align: left;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    cursor: text;
    font-family: inherit;
    font-size: 12px;
    line-height: 1.4;
    width: 100%;
    transition: border-color 150ms ease-out, background 150ms ease-out, color 150ms ease-out;
    /* clamp to 2 lines, ellipsis after */
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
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

  .sound-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    background: color-mix(in srgb, var(--accent) 12%, var(--surface-2));
    border: 1px solid color-mix(in srgb, var(--accent) 25%, var(--border));
    border-radius: var(--radius-pill);
    font-size: 11px;
    color: var(--text);
    align-self: center;
    max-width: 100%;
    overflow: hidden;
  }
  .sound-pill-icon {
    color: var(--accent);
    font-size: 11px;
  }
  .sound-pill-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .actions {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
    justify-content: center;
    opacity: 0;
    transition: opacity 200ms var(--ease-out-expo);
    margin-top: auto;
  }
  .card:hover .actions,
  .card:focus-within .actions {
    opacity: 1;
  }

  .action {
    background: transparent;
    color: var(--text-dim);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px 8px;
    font-family: inherit;
    font-size: 11px;
    cursor: pointer;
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
    max-width: 380px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.4);
  }
  .modal-wide {
    max-width: 540px;
    width: 90%;
    display: flex;
    flex-direction: column;
    max-height: 80vh;
  }
  .modal h2 {
    font-family: var(--font-display);
    font-size: 22px;
    font-weight: 400;
    margin: 0 0 var(--space-3);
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
    margin-top: var(--space-3);
  }
  .modal-actions .action {
    font-size: 13px;
    padding: var(--space-2) var(--space-3);
  }

  .search {
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-2) var(--space-3);
    font-family: inherit;
    font-size: 13px;
    margin-bottom: var(--space-3);
    outline: none;
  }
  .search:focus {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
  }
  .library-list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-right: -8px;
    padding-right: 8px;
  }
  .library-row {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .library-row:hover {
    border-color: color-mix(in srgb, var(--accent) 30%, var(--border));
  }
  .play-mini {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--accent);
    color: #1a1a1f;
    border: none;
    font-size: 11px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .library-meta {
    min-width: 0;
  }
  .library-name {
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .library-desc {
    font-size: 11px;
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .empty-search {
    text-align: center;
    color: var(--text-dim);
    font-size: 13px;
    padding: var(--space-3);
  }

  .primary-action {
    background: var(--accent);
    color: #1a1a1f;
    border-color: var(--accent);
  }
  .primary-action:hover {
    filter: brightness(1.08);
    background: var(--accent);
    color: #1a1a1f;
  }
</style>
