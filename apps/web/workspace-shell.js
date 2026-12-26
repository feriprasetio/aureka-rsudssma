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
  const desktop = matchMedia('(min-width:960px)');
  function dismissMobile() {
    if (mobileMenu()) window.dispatchEvent(new Event('aureka-dismiss-menu'));
  }
  // A breakpoint change must not animate the desktop rail across the mobile page.
  desktop.addEventListener('change', () => {
    if (!desktop.matches) return;
    root.removeAttribute('data-drawer-motion');
    dismissMobile();
  });
  document.addEventListener('click', event => {
    if (!desktop.matches && event.target.closest('#mobile-menu-toggle')) {
      root.setAttribute('data-drawer-motion', '');
    }
  }, true);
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
    const openImport = () => requestAnimationFrame(() => {
      if (location.hash !== link.hash) return;
      const trigger = find('#worksheet-open');
      trigger?.focus({preventScroll:true});
      trigger?.click();
    });
    if (location.hash === link.hash) openImport();
    else window.addEventListener('hashchange', openImport, {once:true});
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
    if (['ArrowDown','ArrowUp'].includes(e.key) && e.target.id === 'workspace-global-query') {
      const first = e.key==='ArrowDown' ? find('.workspace-search-results a') : find('.workspace-search-results li:last-child a');
      if (first) { e.preventDefault(); first.focus(); }
    }
    if (e.target.matches('.workspace-search-results a') && ['ArrowUp','ArrowDown'].includes(e.key)) {
      e.preventDefault();
      const row = e.target.closest('li');
      if (e.key === 'ArrowUp') (row.previousElementSibling?.querySelector('a') || find('#workspace-global-query')).focus();
      else row.nextElementSibling?.querySelector('a').focus();
    }
  }, true);
  // One active surface. Native dialogs also make the underlying page inert.
  const activeSurface = () => find('dialog[open]') ||
    (mobileMenu() && find('#workspace-nav')) || account() || imports() || appearance();
  const enabled = scope => [...scope.querySelectorAll(
    'a[href],button,input,select,textarea,summary,[tabindex]'
  )].filter(el => el.tabIndex >= 0 && !el.matches(':disabled') && el.checkVisibility({visibilityProperty:true}));
  function cycle(items, index, direction) {
    if (items.length) items[(index + direction + items.length) % items.length].focus();
  }
  document.addEventListener('keydown', e => {
    const surface = activeSurface();
    if (e.key === 'Escape' && mobileMenu() && !find('dialog[open]')) {
      // Escape can arrive before the first animation frame transfers focus.
      e.preventDefault();
      e.stopPropagation();
      dismissMobile();
      find('#mobile-menu-toggle')?.focus({preventScroll:true});
      return;
    }
    if (e.key === 'Tab' && surface) {
      const controls = enabled(surface);
      const index = controls.indexOf(document.activeElement);
      if (index < 0 || (e.shiftKey ? index === 0 : index === controls.length - 1)) {
        e.preventDefault();
        (e.shiftKey ? controls.at(-1) : controls[0])?.focus();
      }
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && surface && !search()) {
      if (surface.matches('dialog')) e.preventDefault();
      else dismiss(document.body);
      return;
    }
    const list = e.target.closest('[role=tablist]');
    if (list && ['ArrowLeft','ArrowRight','Home','End',' '].includes(e.key)) {
      e.preventDefault();
      const tabs = [...list.querySelectorAll('[role=tab]')];
      if (e.key === ' ') return e.target.click();
      if (e.key === 'Home') return tabs[0]?.focus();
      if (e.key === 'End') return tabs.at(-1)?.focus();
      cycle(tabs, tabs.indexOf(e.target), e.key === 'ArrowLeft' ? -1 : 1);
      return;
    }
    if (surface?.matches('details') && !e.target.closest('select,input,textarea') &&
        ['ArrowUp','ArrowDown'].includes(e.key)) {
      e.preventDefault();
      const menu = enabled(surface);
      cycle(menu, menu.indexOf(e.target), e.key === 'ArrowDown' ? 1 : -1);
    }
    if (e.target.id === 'workspace-global-query' && e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      find('.workspace-search-results a')?.click();
    }
    if (e.target.closest('.sheet-grid') && !e.target.matches('input,select,textarea') &&
        ['ArrowDown','ArrowUp','ArrowLeft','ArrowRight'].includes(e.key)) {
      const cell = e.target.closest('td,th');
      if (!cell) return;
      const row = cell.parentElement;
      const horizontal = ['ArrowRight','ArrowLeft'].includes(e.key);
      const cols = [...row.cells].filter(c=>!c.hidden);
      const delta = ['ArrowDown','ArrowRight'].includes(e.key) ? 1 : -1;
      const next = horizontal ? cols[cols.indexOf(cell)+delta] :
        cell.closest('table').rows[row.rowIndex+delta]?.cells[cell.cellIndex];
      if (next) {
        e.preventDefault();
        next.querySelector('button,input')?.focus();
      }
    }
  },true);
  document.addEventListener('click', e => {
    if (e.target.matches('dialog[open]')) {
      const rect=e.target.getBoundingClientRect();
      if (e.clientX<rect.left || e.clientX>rect.right || e.clientY<rect.top || e.clientY>rect.bottom)
        e.target.requestClose();
    }
  });
  document.addEventListener('pointerdown', e => {
    if(e.target.matches('.sidebar-backdrop')) {
      e.preventDefault();
      find('#mobile-menu-toggle')?.focus();
    }
  }, true);
  document.addEventListener('close', e => {
    if (e.target.matches('.sheet-dialog')) find('#worksheet-open')?.focus();
    if (e.target.id==='workspace-search-panel' && !e.target.open && !find('dialog[open]')) find('.header-search-trigger')?.focus({preventScroll:true});
  }, true);
  // All messages are fixed strings. Never include field values or server response bodies.
  let toastTimer;
  function toast(text, tone) {
    const item=find('.ui-toast');
    if (!item) return;
    clearTimeout(toastTimer);
    item.dataset.tone=tone;
    item.querySelector('span').textContent=text;
    item.hidden=false;
    const close=()=>{item.hidden=true;};
    item.querySelector('button').onclick=close;
    if(tone!=='danger') toastTimer=setTimeout(close,5000);
  }
  function connection() {
    const banner=find('#network-notice');
    if (banner) banner.hidden=navigator.onLine;
  }
  window.addEventListener('offline', connection);
  window.addEventListener('online', () => {
    connection();
    toast('Koneksi pulih. Periksa data sebelum melanjutkan.', 'success');
  });
  document.addEventListener('change', e => {
    if (e.target.matches('.table-actions select')) toast('Tampilan kolom diperbarui.', 'info');
  });
  document.addEventListener('click',e=>{
    if(e.target.closest('.cell-value')) requestAnimationFrame(()=>find('.cell-editor')?.select());
  });
  document.addEventListener('keydown',e=>{
    if(e.target.matches('.cell-editor') && ['Enter','Escape'].includes(e.key)){
      const cell=e.target.closest('td');
      const row=cell.parentElement.rowIndex, col=cell.cellIndex;
      requestAnimationFrame(()=>{
        const grid=find('.worksheet-result table');
        (grid?.rows[row]?.cells[col]?.querySelector('button') || find('.worksheet-result input[type=search]'))?.focus();
      });
    }
  },true);
  function routeChanged(focus) {
    connection();
    for (const group of document.querySelectorAll('[role=tablist]')) {
      const first=group.querySelector('[aria-selected=true]') || group.querySelector('[role=tab]');
      if(first) first.tabIndex=0;
    }
    for(const table of document.querySelectorAll('.table-scroll')) {
      if(!table.hasAttribute('tabindex')) table.tabIndex=0;
    }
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
  const syncHeaderElevation = () => {
    const h = header || find('.aureka-header, .topbar');
    if (h) h.classList.toggle('scrolled', window.scrollY > 4);
  };
  window.addEventListener('scroll', syncHeaderElevation, { passive: true });
  syncHeaderElevation();
  document.fonts.ready.then(updateArrows);
})();
