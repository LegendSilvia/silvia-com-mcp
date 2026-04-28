// Tauri serves built static files; SvelteKit runs as an SPA with adapter-static.
// `prerender = true` produces a real .html per route at build time; the SPA fallback
// (index.html, configured in svelte.config.js) catches anything dynamic.
export const ssr = false;
export const prerender = true;
