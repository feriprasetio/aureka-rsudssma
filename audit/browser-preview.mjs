// Browser interaction checks against locally served synthetic WASM build.
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
const browser=await chromium.launch({headless:true,args:['--no-sandbox']});
try {
 const page=await browser.newPage({viewport:{width:1280,height:800}});
 const errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.goto('http://127.0.0.1:8765/',{waitUntil:'networkidle'});
 await page.locator('#calculate').waitFor();
 const kinds=['sum','coverage','clinical-pathway','incident-grading','realcost','logbook','spm'];
 for(const kind of kinds){
   await page.selectOption('#calculator',kind);
   await page.click('#calculate');
   const result=JSON.parse(await page.locator('#result').innerText());
   assert.notEqual(result,null,kind);
   if(kind==='sum')assert.equal(result.sum,6);
   if(kind==='coverage')assert.equal(result.percentage,80);
   if(kind==='spm')assert.equal(result.aggregate.value,26/30*100);
 }
 await page.selectOption('#calculator','sum');
 await page.fill('#synthetic-input','{"patient_id":"synthetic","values":[1]}');
 await page.click('#calculate');
 assert.match(await page.locator('#result').innerText(),/Input tidak valid/);
 await page.click('#reset');
 await page.click('#calculate');
 assert.equal(JSON.parse(await page.locator('#result').innerText()).sum,6);
 for(const theme of ['alkadrie','minimalis','modern'])for(const mode of ['light','dark','system']){
   await page.selectOption('#theme',theme);
   await page.selectOption('#mode',mode);
   assert.equal(await page.locator('.shell').getAttribute('data-theme'),theme);
   assert.equal(await page.locator('.shell').getAttribute('data-mode'),mode);
 }
 await page.setViewportSize({width:390,height:844});
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth),true);
 assert.deepEqual(errors,[]);
 console.log('AUREKA_BROWSER_PREVIEW=7 calculators, 9 theme/mode selections, invalid input, reset, mobile width');
}finally{await browser.close();}
