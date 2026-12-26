// Synthetic browser transport. The parent Rust test invokes the native
// repository directly. No published endpoint or external network access.
import {chromium} from "playwright";
import {createInterface} from "node:readline";
import {readFile} from "node:fs/promises";
import {resolve, extname} from "node:path";
import assert from "node:assert/strict";

const base="http://127.0.0.1:8765";
const root=resolve(process.env.AUREKA_EPISODE_DIST);
const mime={".html":"text/html",".js":"text/javascript",".css":"text/css",".wasm":"application/wasm",".svg":"image/svg+xml",".png":"image/png",".webp":"image/webp",".glb":"model/gltf-binary",".webmanifest":"application/manifest+json"};
const input=createInterface({input:process.stdin});
const messages=input[Symbol.asyncIterator]();
const browser=await chromium.launch({headless:true,args:["--no-sandbox"]});
try{
  for(const room of [6,2]){
    const page=await browser.newPage({serviceWorkers:"block",viewport:{width:room===6?390:1366,height:850}});
    page.setDefaultTimeout(10000);
    let failures=1;
    const errors=[];
    page.on("pageerror",e=>errors.push(e.message));
    await page.route("**/*",async route=>{
      const req=route.request(),url=new URL(req.url());
      if(url.origin!==base)return route.abort();
      if(url.pathname==="/__ci/logbook"){
        assert.equal(req.headers().authorization,undefined);
        const body=req.method()==="POST"?req.postDataJSON():null;
        if(body && failures--===1)return route.fulfill({status:503,body:""});
        process.stdout.write(JSON.stringify({room,body})+"\n");
        const {value}=await messages.next();
        return route.fulfill({json:JSON.parse(value),headers:{"cache-control":"no-store"}});
      }
      const file=resolve(root,url.pathname.slice(1)||"index.html");
      if(!file.startsWith(root+"/")||!mime[extname(file)])return route.abort();
      const data=await readFile(file).catch(()=>null);
      if(!data)return route.abort();
      return route.fulfill({body:data,contentType:mime[extname(file)]});
    });
    await page.goto(base+"/?logbook-ci=1#/indikator-mutu/form-logbook");
    const form=page.locator("#episode-ci");
    const save=form.getByRole("button",{name:"Simpan laporan"});
    await save.click();
    await form.getByText(/Lengkapi isian/).waitFor();
    assert.doesNotMatch(await form.innerText(),/pembilang|penyebut/i);
    await form.getByLabel(room===6?"Nama Pasien":"Gangguan IT").fill("SYNTHETIC-ONLY");
    if(room===6)await form.getByLabel("No. Rekam Medis").fill("00000002");
    await form.getByLabel(room===6?"Waktu Masuk":"Tanggal Keluhan").fill("2026-04-30T23:55");
    const answers=form.locator("fieldset > label select");
    assert.equal(await answers.count(),2);
    await answers.nth(0).selectOption({label:"Ya"});
    await answers.nth(1).selectOption({label:"Tidak"});
    await save.click();
    await form.getByText(/Gagal menyimpan/).waitFor();
    assert.equal(await answers.nth(1).inputValue(),"1");
    await save.click();
    await form.getByText("Catatan tersimpan.").waitFor();
    await page.reload();
    assert.equal(await answers.nth(0).inputValue(),"0");
    assert.equal(await answers.nth(1).inputValue(),"1");
    await answers.nth(1).selectOption({label:"Ya"});
    await save.click();
    await form.getByText("Catatan tersimpan.").waitFor();
    await page.reload();
    assert.equal(await answers.nth(1).inputValue(),"0");
    assert.equal(await page.evaluate(()=>JSON.stringify([localStorage,sessionStorage]).includes("SYNTHETIC-ONLY")),false);
    assert.deepEqual(errors,[]);
    await page.close();
  }
}finally{input.close();process.stdin.unref();await browser.close();}
