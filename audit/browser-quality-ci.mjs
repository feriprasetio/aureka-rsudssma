// Run only against loopback development listeners (separate backend and frontend).
import assert from 'node:assert/strict';
import {chromium} from 'playwright';

function loopback(name) {
  const address=process.env[name];
  assert.ok(address, name + ' is required');
  const url=new URL(address);
  assert.equal(url.protocol,'http:');
  assert.equal(url.hostname,'127.0.0.1');
  assert.ok(url.port);
  assert.equal(url.username,'');
  assert.equal(url.password,'');
  assert.equal(url.hash,'');
  return url;
}

const frontend=loopback('AUREKA_QUALITY_BROWSER_FRONTEND_URL');
const backend=loopback('AUREKA_QUALITY_BROWSER_HARNESS_URL');
// Test-only credential exists in the Node harness, never in browser state or headers.
const token=process.env.AUREKA_QUALITY_BROWSER_SYNTHETIC_TOKEN;
assert.ok(token && /^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(token),'synthetic harness token required');
assert.notEqual(frontend.origin,backend.origin,'isolated frontend and backend listeners required');
assert.equal(frontend.search,'');
if(backend.search){
  assert.deepEqual([...backend.searchParams.keys()].sort(),['limit','room_id','year']);
  assert.equal(backend.searchParams.get('room_id'),'30');
  assert.equal(backend.searchParams.get('year'),'2027');
  assert.equal(backend.searchParams.get('limit'),'1');
}
const browser=await chromium.launch({headless:true,args:['--no-sandbox']});
try {
  const context=await browser.newContext({serviceWorkers:'block'});
  const page=await context.newPage();
  const errors=[];
  const bridged=[];
  const bridge=new URL('/__ci/quality-browser-bridge', frontend.origin).href;
  page.on('pageerror',error=>errors.push(error.message));
  await page.route('**/*',async route=>{
    const request=route.request();
    if(new URL(request.url()).origin!==frontend.origin)return route.abort();
    if(request.url()!==bridge)return route.continue();
    assert.equal(request.method(),'GET');
    assert.equal(request.headers()['authorization'],undefined);
    assert.equal(request.headers()['cookie'],undefined);
    try {
      const res=await fetch(backend,{headers:{Authorization:'Bearer '+token},redirect:'error',signal:AbortSignal.timeout(10_000)});
      assert.equal(res.status,200);
      assert.match(res.headers.get('content-type')??'',/^application\/json\b/i);
      const body=await res.text();
      assert.ok(Buffer.byteLength(body)<65_536,'bounded synthetic payload');
      bridged.push(JSON.parse(body));
      return route.fulfill({status:200,contentType:'application/json',body});
    } catch (error) {
      errors.push(String(error));
      return route.fulfill({status:503,contentType:'application/json',body:'{}'});
    }
  });
  const browse=new URL(frontend);
  browse.hash='#/indikator-mutu/monitoring';
  await page.goto(browse.href);
  await page.locator('#qa-ready').waitFor();
  assert.equal(await page.locator('[data-quality-mode]').getAttribute('data-quality-mode'),'fixtures');
  assert.equal(bridged.length,0,'fixture UI must not contact the harness by default');

  browse.search='?quality-ci=1';
  await page.goto(browse.href);
  await page.locator('#qa-ready').waitFor();
  assert.equal(await page.locator('[data-quality-mode]').getAttribute('data-quality-mode'),'ci-loopback');
  assert.equal(await page.locator('#qa-scenario').isVisible(),false);
  assert.equal(bridged.length,1);
  const result=bridged[0];
  assert.equal(result.room_id,30);
  assert.equal(result.year,2027);
  for(const key of ['profiles','month_counts','reporting_status']){
    assert.equal(result[key].room_id,result.room_id);
    assert.equal(result[key].year,result.year);
  }
  assert.ok(result.profiles.items.length>0);
  assert.equal(await page.locator('#qa-profiles li').count(),result.profiles.items.length);
  for(const [index, profile] of result.profiles.items.entries()){
    assert.equal(await page.locator('#qa-profiles li small').nth(index).innerText(),profile.code);
  }
  const sampleCount=result.month_counts.items[0];
  const sampleReport=result.reporting_status.items[0];
  assert.ok(sampleCount && sampleReport,'fixture must exercise both projections');
  await page.selectOption('#qa-month',String(sampleCount.month));
  assert.ok((await page.locator('#qa-counts').innerText()).includes(sampleCount.measurement_grain+': '+sampleCount.total));
  await page.selectOption('#qa-month',String(sampleReport.month));
  assert.ok((await page.locator('#qa-reports').innerText()).includes('Jumlah laporan: '+sampleReport.total));
  assert.deepEqual(errors,[]);
  console.log('AUREKA_QUALITY_CI_BROWSER=real loopback harness envelope rendered; fixtures made zero harness requests');
}finally{await browser.close();}
