<script lang="ts">
  import '../app.css';
  import { onMount } from 'svelte';
  import { loadSettings } from '$lib/stores.svelte';

  let { children } = $props();

  onMount(() => {
    // Load settings + apply theme to <html>. Runs in both windows; harmless
    // for the overlay (its theme vars get overwritten per-show via payload).
    loadSettings().catch((e) => {
      console.error('[silvia] failed to load settings:', e);
    });
  });
</script>

{@render children()}
