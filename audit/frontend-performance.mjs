// Reproducible synthetic browser benchmark: no production traffic, no credentials.
import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile, readdir, writeFile } from 'node:fs/promises';
import { resolve, extname } from 'node:path';
import { gzipSync, brotliCompressSync } from 'node:zlib';
const root = resolve(process.argv[2]);
const output = process.argv[3];
const headers = await readFile(resolve(root, '_headers'), 'utf8');
const csp = headers.match(/^  Content-Security-Policy: (.+)$/m)?.[1];
assert.ok(csp);
const assets = new Map();
async function scan(dir, prefix = '') {
  for (const entry of await readdir(dir, {withFileTypes:true})) {
    if(entry.name.startsWith('.'))continue;
    const name = prefix + entry.name;
    if (entry.isDirectory()) await scan(resolve(dir, entry.name), name + '/');
    else if (entry.isFile() && !name.startsWith('_')) {
      const bytes = await readFile(resolve(dir, entry.name));
      assets.set('/'+name, {bytes, gzip:gzipSync(bytes), brotli:brotliCompressSync(bytes)});
    }
  }
}
await scan(root);
const types={'.html':'text/html; charset=utf-8','.js':'text/javascript','.css':'text/css','.wasm':'application/wasm','.glb':'model/gltf-binary'};
const server=createServer((req,res)=>{
  const path=new URL(req.url,'http://localhost').pathname;
  const key=path==='/'?'/index.html':path;
  const asset=assets.get(key);
  if(!asset){res.writeHead(404);res.end();return;}
  const rule=headers.split('\n').findIndex(line=>line===path);
  const cache=rule>=0?headers.split('\n')[rule+1]?.trim().replace(/^Cache-Control: /,''):'no-cache';
  const zipped=String(req.headers['accept-encoding']).includes('gzip');
  const body=zipped?asset.gzip:asset.bytes;
  res.writeHead(200,{'content-type':types[extname(key)]||'application/octet-stream','content-security-policy':csp,'cache-control':cache,'vary':'Accept-Encoding',...(zipped?{'content-encoding':'gzip'}:{}),'content-length':body.length});
  res.end(body);
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const url='http://127.0.0.1:'+server.address().port+'/';
const browser=await chromium.launch({headless:true,args:['--no-sandbox']});
const result={profile:process.env.AUREKA_BENCH_PROFILE||'default',scope:'synthetic local gzip server; 390x844; 4x CPU slowdown; 10 Mbps/80ms; not a production SLA',assets:[...assets].map(([name,a])=>({name,raw_bytes:a.bytes.length,gzip_bytes:a.gzip.length,brotli_bytes:a.brotli.length})),runs:[]};
try {
  const wasm=result.assets.filter(x=>x.name.endsWith('.wasm'));
  assert.ok(wasm.length>0);
  assert.ok(wasm.reduce((n,x)=>n+x.raw_bytes,0)<=6500000,'WASM raw size regression');
  assert.ok(wasm.reduce((n,x)=>n+x.gzip_bytes,0)<=2250000,'WASM gzip size regression');
  for(let i=0;i<3;i++){
    const ctx=await browser.newContext({viewport:{width:390,height:844},isMobile:true,deviceScaleFactor:2,hasTouch:true});
    const page=await ctx.newPage();const errors=[];page.on('pageerror',e=>errors.push(e.message));
    const cdp=await ctx.newCDPSession(page);
    await cdp.send('Network.enable');
    await cdp.send('Network.emulateNetworkConditions',{offline:false,latency:80,downloadThroughput:1250000,uploadThroughput:250000});
    await cdp.send('Emulation.setCPUThrottlingRate',{rate:4});
    await page.addInitScript(()=>{
      window.__boot=0;window.__lcp=0;window.__tasks=[];window.__timers=new Set();window.__cls=0;
      let sessionValue=0,sessionStart=0,lastShift=0;
      new PerformanceObserver(list=>{for(const e of list.getEntries()){if(e.hadRecentInput)continue;if(e.startTime-lastShift>1000||e.startTime-sessionStart>5000){sessionValue=0;sessionStart=e.startTime;}sessionValue+=e.value;lastShift=e.startTime;window.__cls=Math.max(window.__cls,sessionValue);}}).observe({type:'layout-shift',buffered:true});
      addEventListener('TrunkApplicationStarted',()=>window.__boot=performance.now());
      new PerformanceObserver(list=>{for(const e of list.getEntries())window.__lcp=e.startTime}).observe({type:'largest-contentful-paint',buffered:true});
      new PerformanceObserver(list=>{for(const e of list.getEntries())window.__tasks.push(e.duration)}).observe({type:'longtask',buffered:true});
      const originalSet=window.setInterval.bind(window), originalClear=window.clearInterval.bind(window);
      window.setInterval=(fn,delay,...args)=>{const id=originalSet(fn,delay,...args);if(delay===200)window.__timers.add(id);return id;};
      window.clearInterval=id=>{window.__timers.delete(id);return originalClear(id);};
    });
    const measure=async()=>{await page.locator('#actionable-dashboard').waitFor();await page.waitForFunction(()=>window.__boot>0);await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));return page.evaluate(()=>({boot_ms:Math.round(window.__boot),lcp_ms:Math.round(window.__lcp),cls:Number(window.__cls.toFixed(4)),fcp_ms:Math.round(performance.getEntriesByName('first-contentful-paint')[0]?.startTime||0),longtask_ms:Math.round(window.__tasks.reduce((n,x)=>n+x,0)),dom_nodes:document.querySelectorAll('*').length,hidden_lab_nodes:document.querySelectorAll('#preview *').length,hidden_search_nodes:document.querySelectorAll('#workspace-search-panel *').length,transfer_bytes:performance.getEntriesByType('resource').reduce((n,x)=>n+x.transferSize,0),wasm_transfer:performance.getEntriesByType('resource').filter(x=>x.name.endsWith('.wasm')).reduce((n,x)=>n+x.transferSize,0)}));};
    await page.goto(url+'#/dashboard');const cold=await measure();
    assert.equal(cold.hidden_lab_nodes,0,'Direct dashboard must not build hidden laboratory');
    assert.equal(await page.locator('.workspace-search-results li').count(),0,'Closed search must not build results');
    await page.reload();const warm=await measure();
    assert.ok(cold.wasm_transfer>0,'Cold WASM transfer must be measured');
    assert.equal(warm.wasm_transfer,0,'Fingerprinted WASM must reuse browser cache');
    const start=Date.now();
    await page.evaluate(()=>location.hash='#/peningkatan-kinerja-klinis/clinical-pathway');
    await page.locator('#cp-diagnosis-list').waitFor();
    const route_ms=Date.now()-start;
    if(i===0){
      await page.getByRole('button',{name:'Cari modul / halaman'}).click();
      await page.locator('.workspace-search-results li').first().waitFor();
      await page.locator('#workspace-global-query').fill('Clinical Pathway');
      assert.ok(await page.locator('.workspace-search-results li').count()>0);
      await page.locator('#workspace-global-query').press('Escape');
      assert.equal(await page.locator('.workspace-search-results li').count(),0);
      await page.evaluate(()=>location.hash='#preview');
      await page.locator('#calculate').waitFor();
      await page.locator('#synthetic-input').fill('{"values":[2,3]}');
      await page.evaluate(()=>location.hash='#/dashboard');
      await page.locator('#actionable-dashboard').waitFor();
      await page.evaluate(()=>location.hash='#preview');
      await page.locator('#calculate').waitFor();
      assert.equal(await page.locator('#synthetic-input').inputValue(),'{"values":[2,3]}','Laboratory state preserved after first visit');
      await page.evaluate(()=>location.hash='#/indikator-mutu/monitoring');
      await page.locator('#qa-ready').waitFor();
      await page.evaluate(()=>window.__profiles=document.querySelector('#qa-profiles'));
      await page.selectOption('#qa-month','2');
      assert.match(await page.locator('#qa-counts').innerText(),/monthly: 0/);
      assert.ok(await page.evaluate(()=>window.__profiles===document.querySelector('#qa-profiles')),'Monthly filter must preserve profile DOM');
      await page.evaluate(()=>location.hash='#/nara-ai');
      const mascot=page.locator('.nara-mascot-card');await mascot.waitFor();
      assert.equal(await page.evaluate(()=>window.__timers.size),0,'Idle mascot must not schedule animation');
      const portrait=mascot.getByRole('img',{name:'Avatar NARA'});
      await portrait.waitFor();
      await portrait.evaluate(image=>image.decode());
      assert.match(await portrait.getAttribute('src'),/nara-tengkawang-portrait\.webp$/);
      assert.equal(await mascot.locator('button,select,input,output').count(),0,'Approved portrait has no legacy 3D controls');
      assert.equal(await portrait.evaluate(img=>getComputedStyle(img).animationIterationCount),'1','Portrait motion is finite');
      await page.emulateMedia({reducedMotion:'reduce'});
      assert.equal(await portrait.evaluate(img=>getComputedStyle(img).animationName),'none','Reduced motion disables portrait animation');
      await page.emulateMedia({reducedMotion:'no-preference'});
      assert.equal(await page.evaluate(()=>performance.getEntriesByType('resource').some(r=>r.name.endsWith('.glb'))),false,'Do not download inactive 3D models');
      assert.equal(await page.evaluate(()=>window.__timers.size),0,'Portrait must not start polling or animation timers');
    }
    const sum_samples=[];
    if(process.env.AUREKA_BENCH_CALCULATION==='1'){
      await page.evaluate(()=>location.hash='#preview');
      await page.locator('#calculate').waitFor({state:'visible'});
      await page.selectOption('#calculator','sum');
      for(let j=0;j<7;j++){
        const values=Array.from({length:2048},(_,k)=>(k+j)%10+1);
        const expected=values.reduce((a,b)=>a+b,0);
        await page.locator('#synthetic-input').fill(JSON.stringify({values}));
        const timing=await page.locator('#calculate').evaluate(async button=>{
          const start=performance.now();
          button.click();
          const dispatch=performance.now()-start;
          await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
          return {dispatch_ms:dispatch,next_paint_proxy_ms:performance.now()-start};
        });
        assert.equal(JSON.parse(await page.locator('#result').innerText()).sum,expected);
        if(j>1)sum_samples.push(timing);
      }
    }
    result.runs.push({cold,warm,route_ms,sum_samples,errors});
    assert.deepEqual(errors,[]);
    await ctx.close();
  }
} finally {
  await writeFile(output,JSON.stringify(result,null,2)+'\n');
  await browser.close();server.close();
}
