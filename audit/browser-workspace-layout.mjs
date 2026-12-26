// Run against the unconfigured synthetic Trunk build served on localhost.
import { chromium } from 'playwright';
import assert from 'node:assert/strict';

const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH, args:['--no-sandbox']});
const page = await browser.newPage({reducedMotion:'reduce'});
const errors = [];
page.on('pageerror', error => errors.push(error.name));
const base='http://127.0.0.1:8765/';
const focused = selector => page.evaluate(s => !!document.activeElement.closest(s), selector);
const press = key => page.keyboard.press(key);
async function bounds(selector) {
  const rect=await page.locator(selector).boundingBox();
  const viewport=page.viewportSize();
  assert.ok(rect && rect.x>=-1 && rect.y>=-1 && rect.x+rect.width<=viewport.width+1 &&
    rect.y+rect.height<=viewport.height+1,selector+' '+JSON.stringify({rect,viewport}));
}
try {
  await page.goto(base+'#/dashboard');
  await page.locator('#dashboard-title').waitFor();
  const contrasts=await page.evaluate(()=>{
    const root=document.documentElement;
    const previous={theme:root.dataset.theme,mode:root.dataset.mode};
    const results=[];
    function luminance(token) {
      const hex=getComputedStyle(root).getPropertyValue('--'+token).trim();
      if(!/^#[0-9a-f]{6}$/i.test(hex)) throw Error('Unexpected color token '+token);
      const [r,g,b]=hex.slice(1).match(/../g).map(component=>{
        const v=parseInt(component,16)/255;
        return v<=0.04045?v/12.92:((v+0.055)/1.055)**2.4;
      });
      return 0.2126*r+0.7152*g+0.0722*b;
    }
    function contrast(a,b){
      const x=luminance(a),y=luminance(b);
      return (Math.max(x,y)+0.05)/(Math.min(x,y)+0.05);
    }
    for(const theme of ['alkadrie','minimalis','modern']) for(const mode of ['light','dark']){
      Object.assign(root.dataset,{theme,mode});
      const surfaces=['canvas','surface','field','elevated'];
      const text=Math.min(...['text','muted','success','warning','danger','info'].flatMap(
        token=>surfaces.map(surface=>contrast(token,surface))));
      const control=Math.min(...surfaces.map(surface=>contrast('control-border',surface)));
      results.push({theme,mode,brand:contrast('brand','canvas'),onBrand:contrast('on-brand','brand'),text,control});
    }
    Object.assign(root.dataset,previous);
    return results;
  });
  console.table(contrasts.map(row=>Object.fromEntries(Object.entries(row).map(([key,v])=>
    [key,typeof v==='number'?v.toFixed(2):v]))));
  for(const row of contrasts){
    assert.ok(Math.min(row.text,row.brand,row.onBrand)>=4.5 && row.control>=3,JSON.stringify(row));
  }
  await page.locator('.skip-link').focus();
  await press('Enter');
  assert.ok(await focused('main'));
  await press('Control+k');
  await page.locator('#workspace-global-query').waitFor();
  const routes = await page.locator('.workspace-search-results a').evaluateAll(links =>
    [...new Set(['#landing','#native-session','#/dashboard',...links.map(link=>link.hash)])]);
  assert.ok(routes.length>=68);
  await press('Escape');
  for (const width of [320,768,1024,1440,1920]) {
    await page.setViewportSize({width,height:width===320?568:900});
    const overflow=[];
    for (const hash of routes) {
      const result=await page.evaluate(async hash=>{
        if (location.hash!==hash) await new Promise(resolve=>{
          window.addEventListener('hashchange',resolve,{once:true});
          location.hash=hash;
        });
        await new Promise(requestAnimationFrame);
        const conflicts=[];
        if(document.documentElement.scrollWidth>innerWidth || document.body.scrollWidth>innerWidth)
          conflicts.push('body');
        const visible = el => el.getClientRects().length && getComputedStyle(el).visibility==='visible';
        const rows = document.querySelectorAll('.topbar,.topbar .preferences,.legacy-mobile-dock,.dashboard-head,.workspace-heading,.workspace-tab-band,.portal-grid,.frame-body,.actions,.public-landing-hero,.public-landing-sections');
        for(const row of rows){
          if(!visible(row))continue;
          const children=[...row.children].filter(el=>visible(el) &&
            !['fixed','absolute'].includes(getComputedStyle(el).position));
          const rects=children.map(child=>child.getBoundingClientRect());
          if(row.scrollWidth>row.clientWidth+2 && getComputedStyle(row).overflowX==='visible') conflicts.push(row.className);
          for(const [i,a] of rects.entries()) for(const b of rects.slice(i+1)){
            if(Math.min(a.right,b.right)-Math.max(a.left,b.left)>2 &&
               Math.min(a.bottom,b.bottom)-Math.max(a.top,b.top)>2) conflicts.push(row.className);
          }
        }
        return [...new Set(conflicts)];
      },hash);
      if(result.length) overflow.push([hash,result]);
    }
    console.log(width,routes.length,'routes',overflow.length,'conflicts',JSON.stringify(overflow.slice(0,4)));
    assert.deepEqual(overflow.slice(0,4),[]);
    await page.evaluate(()=>location.hash='#/indikator-mutu');
    await page.locator('#workspace-route[data-workspace-section="quality-overview"]').waitFor();
    const tabs=page.locator('.legacy-workspace-tabs [role=tab]');
    await tabs.first().focus();
    await press('ArrowRight');
    assert.ok(await tabs.nth(1).evaluate(el=>el===document.activeElement));
    await press('Home');
    assert.ok(await tabs.first().evaluate(el=>el===document.activeElement));
    await page.locator('#header-appearance-trigger').click();
    await bounds('.workspace-header-preferences');
    await press('Escape');
    assert.ok(await focused('#header-appearance-trigger'));
    if(width<960){
      await page.locator('#mobile-menu-toggle').click();
      await bounds('.sidebar');
      await press('Shift+Tab');
      assert.ok(await focused('#workspace-nav'));
      await press('Escape');
      assert.ok(await focused('#mobile-menu-toggle'));
    }
    await press('Control+k');
    await page.locator('#workspace-global-query').waitFor();
    await bounds('#workspace-search-panel');
    await page.locator('#workspace-global-query').fill('clncl pthwy');
    await press('ArrowDown');
    assert.ok(await focused('.workspace-search-results a'));
    await press('Escape');
    await page.waitForFunction(()=>document.activeElement.matches('.header-search-trigger'));
    await press('Meta+k');
    await page.locator('#workspace-global-query').waitFor();
    await press('Shift+Tab');
    await press('Shift+Tab');
    assert.ok(await focused('#workspace-search-panel'));
    await press('Meta+k');
    await page.locator('#workspace-search-panel').waitFor({state:'hidden'});
    assert.equal(await page.evaluate(()=>document.getAnimations().length),0);
  }
  await page.context().setOffline(true);
  await page.locator('#network-notice').waitFor();
  await page.context().setOffline(false);
  await page.locator('[aria-live=polite] .ui-toast').waitFor();
  assert.deepEqual(errors,[]);
}finally{await browser.close();}
