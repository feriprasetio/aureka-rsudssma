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
  const dirtySheet = () => find('.local-sheet[data-unsaved="true"]');
  window.addEventListener('beforeunload', event => {
    if (!dirtySheet()) return;
    event.preventDefault();
    event.returnValue = true;
  });
  document.addEventListener('click', event => {
    const destination = event.target.closest('a[href^="#"],[data-mobile-destination]');
    if (!destination || !dirtySheet() || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    const hash = destination.hash || destination.dataset.mobileDestination;
    if (hash === location.hash || hash === '#main-content') return;
    if (!window.confirm('Perubahan lembar kerja belum disimpan. Tinggalkan halaman ini?')) {
      event.preventDefault();
      event.stopPropagation();
    }
  }, true);
  document.addEventListener('keydown', event => {
    if (event.defaultPrevented || event.altKey || !(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== 's') return;
    const save = find('#sheet-save');
    if (save) {
      event.preventDefault();
      if (!save.disabled) save.click();
    }
  });
  const account = () => find('.account-menu[open]');
  const mobileMenu = () => find('#mobile-menu-toggle[aria-expanded="true"]');
  const desktop = matchMedia('(min-width:769px)');
  function dismissMobile() {
    if (mobileMenu()) window.dispatchEvent(new Event('aureka-dismiss-menu'));
  }
  desktop.addEventListener('change', dismissMobile);
  const appearance = () => find('.workspace-topbar .header-appearance[open]');
  const search = () => find('.header-search-trigger[aria-expanded="true"]');
  const imports = () => find('.import-center[open]');
  document.addEventListener('click', event => {
    if (event.target.closest('.account-menu a, .header-appearance a, #workspace-nav a')) {
      dismiss(document.body);
    }
    const link = event.target.closest('.import-center a');
    if (!link) return;
    imports()?.removeAttribute('open');
    const focusFile = () => requestAnimationFrame(() => {
      if (location.hash !== link.hash) return;
      const panel = find('#csv-preflight');
      if (panel) {
        panel.open = true;
        panel.querySelector('summary').focus();
        panel.scrollIntoView({block:'center'});
      }
    });
    if (location.hash === link.hash) focusFile();
    else window.addEventListener('hashchange', focusFile, {once:true});
  });
  function dismiss(target) {
    if (!target.closest('.account-menu')) account()?.removeAttribute('open');
    if (!target.closest('#workspace-nav, #mobile-menu-toggle')) dismissMobile();
    if (desktop.matches && !find('.shell[data-spatial-mode="expanded"]:is([data-spatial-position="left"],[data-spatial-position="right"])')) {
      for (const group of document.querySelectorAll('#workspace-nav details[open]')) {
        if (!group.contains(target)) group.open = false;
      }
    }
    if (!target.closest('.import-center')) imports()?.removeAttribute('open');
    if (!target.closest('.header-appearance')) appearance()?.removeAttribute('open');
    if (!target.closest('.header-search') && search()) window.dispatchEvent(new Event('aureka-dismiss-search'));
  }
  document.addEventListener('pointerdown', e => dismiss(e.target));
  document.addEventListener('focusin', e => dismiss(e.target));
  document.addEventListener('keydown', e => {
    const panel = account() || imports() || appearance();
    if (e.key === 'Escape' && panel) {
      e.stopPropagation();
      panel.open = false;
      panel.querySelector('summary').focus();
      e.preventDefault();
      return;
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
  let detailOpener;
  document.addEventListener('click', e => {
    const button = e.target.closest('.priority-item,.row-detail,.detail-toggle[aria-expanded="false"]');
    if (!button) return;
    detailOpener = button;
    requestAnimationFrame(() => {
      const panel = find('#context-panel:not([hidden])');
      if (!panel || matchMedia('(min-width:1180px)').matches) return;
      panel.focus();
      panel.scrollIntoView({block:'nearest'});
    });
  }, true);
  window.addEventListener('aureka-detail-closed', () => {
    if (detailOpener?.isConnected) detailOpener.focus();
    detailOpener = null;
  });
  document.addEventListener('click', async e => {
    if (!e.target.closest('#copy-workspace-link')) return;
    const panel = find('#workspace-share-panel');
    const field = panel.querySelector('input');
    const status = panel.querySelector('[role=status]');
    const url = new URL(location.href);
    url.search = '';
    url.hash = field.dataset.route;
    if (!url.hash.startsWith('#/') || !['/','/index.html','/aureka-rsudssma/','/aureka-rsudssma/index.html'].includes(url.pathname)) {
      status.textContent = 'Alamat halaman tidak didukung.';
      return;
    }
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
    detailOpener = null;
    const previous = document.activeElement;
    requestAnimationFrame(() => routeChanged(document.activeElement === previous || document.activeElement === document.body));
  });
  document.fonts.ready.then(updateArrows);
})();
