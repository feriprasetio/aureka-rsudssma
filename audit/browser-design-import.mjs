// Test the isolated design reference. Never send its assets or fixtures to another origin.
import { chromium } from "playwright";
import assert from "node:assert/strict";
const browser = await chromium.launch({headless:true});
try {
  const page = await browser.newPage();
  const base = "http://127.0.0.1:8765/";
  await page.route("**/*", route => route.request().url() === base
    ? route.fulfill({contentType:"text/html",path:"apps/web/design-preview/index.html"})
    : route.abort());
  await page.goto(base);
  const trigger = page.locator("#importBtn");
  const modal = page.getByRole("dialog",{name:"Pratinjau impor"});
  for (const action of ["Escape","Tutup","Kembali","backdrop"]) {
    await trigger.click();
    await modal.waitFor();
    assert.match(await modal.innerText(),/Validasi berkas belum tersedia/);
    assert.equal(await modal.locator("input, #importValidate").count(),0);
    for (const key of ["Shift+Tab","Tab","Tab","Tab"]) {
      await page.keyboard.press(key);
      assert.ok(await modal.evaluate(el=>el.contains(document.activeElement)));
    }
    if (action==="Escape") await page.keyboard.press(action);
    else if (action==="backdrop") await page.mouse.click(4,4);
    else await modal.getByRole("button",{name:action}).click();
    await modal.waitFor({state:"hidden"});
    await page.waitForFunction(()=>document.activeElement?.id==="importBtn");
  }
} finally {
  await browser.close();
}
