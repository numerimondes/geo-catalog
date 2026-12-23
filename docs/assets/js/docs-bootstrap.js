// Apply the appearance before the first paint, and let the reader restore its
// own scroll position after the embedded fonts and Markdown are ready.
(() => {
  let theme = 'system';
  try { theme = localStorage.getItem('geo-catalog:appearance') || theme; } catch {}
  if (!['system', 'light', 'dark'].includes(theme)) theme = 'system';
  document.documentElement.dataset.appearance = theme;
  document.documentElement.dataset.theme = theme === 'system'
    ? (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light') : theme;
  document.documentElement.classList.add('booting');
  if ('scrollRestoration' in history) history.scrollRestoration = 'manual';
  // If a module fails, expose the page rather than keeping it hidden forever.
  setTimeout(() => document.documentElement.classList.remove('booting'), 2000);
})();
