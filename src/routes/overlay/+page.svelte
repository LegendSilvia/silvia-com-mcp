<script lang="ts">
  import { onMount } from 'svelte';
  import { listen, emit } from '@tauri-apps/api/event';
  import { convertFileSrc } from '@tauri-apps/api/core';

  type Position = 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';

  type ThemeVars = {
    bubbleBg: string;
    bubbleText: string;
    accent: string;
  };

  type OverlayPayload = {
    text: string | null;
    stickerUrl: string;
    soundUrl: string | null;
    soundVolume: number;
    durationMs: number;
    position: Position;
    themeVars: ThemeVars;
    textScale: number;
    uiScale: number;
    stickerScale: number;
  };

  let payload: OverlayPayload | null = $state(null);
  let renderKey = $state(0);
  let exiting = $state(false);
  let stickerOnly = $derived.by(() => {
    const p = payload;
    return p != null && (!p.text || p.text.trim() === '');
  });

  // Sticker URL is either a SvelteKit-served path (starts with /) for the
  // placeholder, or an absolute Windows path that needs convertFileSrc.
  function resolveStickerSrc(s: string): string {
    return /^[a-zA-Z]:[\\/]/.test(s) ? convertFileSrc(s) : s;
  }

  let exitTimer: ReturnType<typeof setTimeout> | null = null;
  let unmountTimer: ReturnType<typeof setTimeout> | null = null;

  // §7.3 timings — kept in sync with the @keyframes durations below.
  const EXIT_MS = 220;
  const UNMOUNT_BUFFER_MS = 20;

  function clearTimers() {
    if (exitTimer) {
      clearTimeout(exitTimer);
      exitTimer = null;
    }
    if (unmountTimer) {
      clearTimeout(unmountTimer);
      unmountTimer = null;
    }
  }

  function applyThemeVars(p: OverlayPayload) {
    const root = document.documentElement;
    root.style.setProperty('--bubble-bg', p.themeVars.bubbleBg);
    root.style.setProperty('--bubble-text', p.themeVars.bubbleText);
    root.style.setProperty('--accent', p.themeVars.accent);
    root.style.setProperty('--text-scale', String(p.textScale));
    root.style.setProperty('--ui-scale', String(p.uiScale));
    root.style.setProperty('--sticker-scale', String(p.stickerScale));
  }

  function show(p: OverlayPayload) {
    // Interrupt: cancel pending exit, swap content, retrigger entrance via remount.
    clearTimers();
    applyThemeVars(p);

    payload = p;
    exiting = false;
    renderKey += 1;

    exitTimer = setTimeout(() => {
      exiting = true;
      unmountTimer = setTimeout(() => {
        payload = null;
        exiting = false;
        emit('overlay-finished');
      }, EXIT_MS + UNMOUNT_BUFFER_MS);
    }, p.durationMs);
  }

  onMount(() => {
    let unlisten: (() => void) | null = null;
    listen<OverlayPayload>('show-overlay', (event) => {
      show(event.payload);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      unlisten?.();
      clearTimers();
    };
  });
</script>

{#if payload}
  {#key renderKey}
    <div class="stage" data-position={payload.position}>
      {#if stickerOnly}
        <div class="sticker-orbit big">
          <img
            class="sticker sticker-big"
            class:exiting
            src={resolveStickerSrc(payload.stickerUrl)}
            alt=""
            draggable="false"
          />
        </div>
      {:else}
        <div class="cluster" data-position={payload.position}>
          <div class="bubble" class:exiting>
            <p class="bubble-text">{payload.text}</p>
          </div>
          <div class="sticker-orbit small">
            <img
              class="sticker sticker-small"
              class:exiting
              src={resolveStickerSrc(payload.stickerUrl)}
              alt=""
              draggable="false"
            />
          </div>
        </div>
      {/if}
    </div>
  {/key}
{/if}

<style>
  :global(html, body) {
    background: transparent;
    margin: 0;
    overflow: hidden;
  }

  .stage {
    position: fixed;
    inset: 0;
    display: flex;
    padding: var(--space-4);
    pointer-events: none;
  }

  .stage[data-position^='bottom'] {
    align-items: flex-end;
  }
  .stage[data-position^='top'] {
    align-items: flex-start;
  }
  .stage[data-position$='right'] {
    justify-content: flex-end;
  }
  .stage[data-position$='left'] {
    justify-content: flex-start;
  }

  /* Bubble + small sticker side-by-side. Sticker on the side closer to the
     screen edge, bubble inboard from it. */
  .cluster {
    display: flex;
    align-items: flex-end;
    gap: var(--space-3);
  }
  .cluster[data-position$='left'] {
    flex-direction: row;
  }
  .cluster[data-position$='right'] {
    flex-direction: row-reverse;
  }

  /* §7.4 — the bubble */
  .bubble {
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
    backdrop-filter: blur(14px) saturate(140%);
    -webkit-backdrop-filter: blur(14px) saturate(140%);
    border: 1px solid color-mix(in srgb, var(--accent) 18%, transparent);
    animation: bubble-enter 320ms cubic-bezier(0.16, 1, 0.3, 1) both;
    will-change: transform, opacity;
  }
  .bubble.exiting {
    animation: bubble-exit 220ms cubic-bezier(0.7, 0, 0.84, 0) both;
  }
  .bubble-text {
    margin: 0;
  }

  @keyframes bubble-enter {
    from {
      transform: translateY(16px) scale(0.94);
      opacity: 0;
    }
    to {
      transform: translateY(0) scale(1);
      opacity: 1;
    }
  }
  @keyframes bubble-exit {
    from {
      transform: translateY(0) scale(1);
      opacity: 1;
    }
    to {
      transform: translateY(8px) scale(0.96);
      opacity: 0;
    }
  }

  /* Sticker idle micro-motion lives on a wrapper; enter/exit lives on the inner
     img — that way the exit's transform doesn't fight the idle's translateY. */
  .sticker-orbit {
    display: inline-block;
    will-change: transform;
  }
  .sticker-orbit.small {
    animation: sticker-idle 2.4s ease-in-out 480ms infinite;
  }
  .sticker-orbit.big {
    animation: sticker-idle 2.4s ease-in-out 540ms infinite;
  }

  .sticker {
    display: block;
    user-select: none;
    will-change: transform, opacity;
  }

  /* §7.3 small sticker — staggered 80ms after the bubble, slight overshoot.
     `object-fit: contain` preserves the source aspect ratio inside the
     fixed bounding box; without it, portrait/landscape stickers get
     squished into a square. `--sticker-scale` is layered on top of
     `--ui-scale` so the user can independently shrink the chibi while
     leaving bubble + spacing alone. Defaults to 1.0. */
  .sticker-small {
    width: calc(48px * var(--ui-scale) * var(--sticker-scale, 1));
    height: calc(48px * var(--ui-scale) * var(--sticker-scale, 1));
    object-fit: contain;
    animation: sticker-enter-small 320ms cubic-bezier(0.16, 1, 0.3, 1) 80ms both;
  }
  .sticker-small.exiting {
    animation: sticker-exit 220ms cubic-bezier(0.7, 0, 0.84, 0) both;
  }

  /* §7.3 big sticker (text-empty mode) — 380ms with bigger bounce */
  .sticker-big {
    width: calc(180px * var(--ui-scale) * var(--sticker-scale, 1));
    height: calc(180px * var(--ui-scale) * var(--sticker-scale, 1));
    object-fit: contain;
    animation: sticker-enter-big 380ms cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  .sticker-big.exiting {
    animation: sticker-exit 220ms cubic-bezier(0.7, 0, 0.84, 0) both;
  }

  @keyframes sticker-enter-small {
    0% {
      transform: scale(0.85);
      opacity: 0;
    }
    60% {
      transform: scale(1.05);
      opacity: 1;
    }
    100% {
      transform: scale(1);
      opacity: 1;
    }
  }
  @keyframes sticker-enter-big {
    0% {
      transform: scale(0.6);
      opacity: 0;
    }
    60% {
      transform: scale(1.08);
      opacity: 1;
    }
    100% {
      transform: scale(1);
      opacity: 1;
    }
  }
  @keyframes sticker-exit {
    from {
      transform: scale(1);
      opacity: 1;
    }
    to {
      transform: scale(0.92);
      opacity: 0;
    }
  }
  @keyframes sticker-idle {
    0%,
    100% {
      transform: translateY(0);
    }
    50% {
      transform: translateY(-2px);
    }
  }
</style>
