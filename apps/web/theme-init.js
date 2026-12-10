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
