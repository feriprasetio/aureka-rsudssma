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
      const file = find('#workbook-inspector input[type="file"]');
      file?.focus();
      file?.scrollIntoView({block:"center"});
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
    const previous = document.activeElement;
    requestAnimationFrame(() => routeChanged(document.activeElement === previous || document.activeElement === document.body));
  });
  document.fonts.ready.then(updateArrows);
})();
