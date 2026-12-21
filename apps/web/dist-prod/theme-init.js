// Set the canvas before the stylesheet and WebAssembly bootstrap execute.
try {
  const storedTheme = localStorage.getItem('aureka-theme');
  const theme = storedTheme === 'modern' || storedTheme === 'velvet-onyx' ? 'modern'
    : storedTheme === 'minimalis' || storedTheme === 'warm-silk' ? 'minimalis'
    : 'alkadrie';
  const preference = localStorage.getItem('aureka-mode-preference');
  let mode = 'system';
  if (preference === 'terang') mode = 'light';
  else if (preference === 'gelap') mode = 'dark';
  else if (preference !== 'system') {
    if (storedTheme === 'velvet-onyx') mode = 'dark';
    else if (storedTheme === 'porcelain' || storedTheme === 'warm-silk') mode = 'light';
    else {
      const legacy = localStorage.getItem('aureka-mode');
      if (legacy === 'terang') mode = 'light';
      if (legacy === 'gelap') mode = 'dark';
    }
  }
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.mode = mode;
} catch {
  // The HTML defaults remain available when storage is blocked.
}

// Keep browser chrome consistent with the persisted theme, including system mode.
const aurekaColorScheme = window.matchMedia('(prefers-color-scheme: dark)');
function syncAurekaFavicon() {
  const root = document.documentElement;
  const theme = ['alkadrie', 'minimalis', 'modern'].includes(root.dataset.theme) ? root.dataset.theme : 'alkadrie';
  const mode = root.dataset.mode === 'dark' || (root.dataset.mode === 'system' && aurekaColorScheme.matches) ? 'dark' : 'light';
  const chrome = document.querySelector('meta[name="theme-color"]');
  const header = getComputedStyle(root).getPropertyValue('--header-bg').trim();
  if (chrome && header) chrome.content = header;
  const icon = document.getElementById('aureka-favicon');
  const href = './favicon-' + theme + '-' + mode + '.svg';
  if (icon && icon.getAttribute('href') !== href) icon.setAttribute('href', href);
}
syncAurekaFavicon();
new MutationObserver(syncAurekaFavicon).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'data-mode'] });
aurekaColorScheme.addEventListener('change', syncAurekaFavicon);
document.addEventListener('DOMContentLoaded', syncAurekaFavicon);
