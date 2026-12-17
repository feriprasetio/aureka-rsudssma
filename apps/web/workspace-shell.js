// Browser layout and focus for the Leptos shell. Route ownership stays in Rust.
(() => {
  const find = selector => document.querySelector(selector);
  const root = document.documentElement;
  const originalTitle = document.title;
  let header, strip;
  function updateArrows() {
    if (!strip) return;
    strip.previousElementSibling.disabled = strip.scrollLeft <= 1;
    strip.nextElementSibling.disabled = strip.scrollLeft + strip.clientWidth >= strip.scrollWidth - 1;
  }
  const observer = new ResizeObserver(() => {
    if (header) root.style.setProperty('--topbar-height', Math.ceil(header.getBoundingClientRect().height) + 'px');
    updateArrows();
  });
  function syncLayout() {
    const next = find('.topbar');
    if (next !== header) {
      if (header) observer.unobserve(header);
      header = next;
      if (header) observer.observe(header);
    }
    const tabs = find('.workspace-tab-band .legacy-workspace-tabs');
    if (tabs !== strip) {
      if (strip) {
        observer.unobserve(strip);
        strip.removeEventListener('scroll', updateArrows);
      }
      strip = tabs;
      if (strip) {
        observer.observe(strip);
        strip.addEventListener('scroll', updateArrows);
      }
    }
    updateArrows();
  }
  const appearance = () => find('.workspace-topbar .header-appearance[open]');
  const search = () => find('.header-search-trigger[aria-expanded="true"]');
  function dismiss(target) {
    if (!target.closest('.header-appearance')) appearance()?.removeAttribute('open');
    if (!target.closest('.header-search')) search()?.click();
  }
  document.addEventListener('pointerdown', e => dismiss(e.target));
  document.addEventListener('focusin', e => {
    if (!e.target.closest('.header-search') && search()) {
      const target = e.target;
      search().click();
      target.focus({preventScroll:true});
    }
    if (!e.target.closest('.header-appearance')) appearance()?.removeAttribute('open');
  });
  document.addEventListener('keydown', e => {
    if (e.key === 'Escape' && appearance() && e.target.closest('.header-appearance')) {
      e.preventDefault();
      e.stopPropagation();
      appearance().open = false;
      find('#header-appearance-trigger').focus();
    }
    if (e.key === 'ArrowDown' && e.target.id === 'workspace-global-query') {
      const first = find('.workspace-search-results a');
      if (first) { e.preventDefault(); first.focus(); }
    }
    if (e.target.matches('.workspace-search-results a') && ['ArrowUp','ArrowDown'].includes(e.key)) {
      e.preventDefault();
      const row = e.target.closest('li');
      if (e.key === 'ArrowUp') (row.previousElementSibling?.querySelector('a') || find('#workspace-global-query')).focus();
      else row.nextElementSibling?.querySelector('a').focus();
    }
  }, true);
  document.addEventListener('click', async e => {
    if (!e.target.closest('#copy-workspace-link')) return;
    const panel = find('#workspace-share-panel');
    const field = panel.querySelector('input');
    const status = panel.querySelector('[role=status]');
    const url = new URL(location.href);
    url.search = '';
    url.hash = field.defaultValue || field.value;
    if (!url.hash.startsWith('#/') || !['/','/index.html','/aureka-rsudssma/','/aureka-rsudssma/index.html'].includes(url.pathname)) {
      status.textContent = 'Alamat halaman tidak didukung.';
      return;
    }
    field.defaultValue = url.hash;
    field.value = url.href;
    try {
      await navigator.clipboard.writeText(url.href);
      status.textContent = 'Tautan disalin.';
    } catch {
      field.focus();
      field.select();
      status.textContent = 'Salin alamat yang dipilih secara manual.';
    }
  });
  function routeChanged(focus) {
    syncLayout();
    const heading = find('#workspace-route h1, #dashboard-title');
    const section = find('.workspace-breadcrumb [aria-current]') || find('.workspace-subtabs [aria-current]') || find('.legacy-workspace-tabs [aria-current]');
    const title = [heading, section, find(".workspace-group-link[aria-current]")].map(el => el?.textContent.trim()).filter(Boolean);
    document.title = title.length ? [...new Set(title), 'AUREKA'].join(' · ') : originalTitle;
    if (focus && heading) {
      heading.tabIndex = -1;
      heading.focus({preventScroll:true});
      window.scrollTo(0,0);
    }
  }
  const mount = new MutationObserver(() => {
    if (!find('.topbar')) return;
    mount.disconnect();
    requestAnimationFrame(() => routeChanged(false));
  });
  mount.observe(document.body, {childList:true, subtree:true});
  if (find('.topbar')) { mount.disconnect(); routeChanged(false); }
  window.addEventListener('hashchange', () => {
    dismiss(document.body);
    requestAnimationFrame(() => routeChanged(true));
  });
  document.fonts.ready.then(updateArrows);
})();
