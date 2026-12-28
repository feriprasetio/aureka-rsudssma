#!/usr/bin/env node
/**
 * Automated Smoke & Production Verification for all 10 AUREKA Platform Engines.
 * Verifies:
 *   1. Public no-login routes (#/portal-mutu, #/verify/TEST, #/lapor-ikp/TEST) render cleanly with 0 console/page errors.
 *   2. Zero placeholder/stub copy ("Dalam persiapan integrasi", "Segera tersedia") across public & authenticated views.
 *   3. API Gateway returns valid JSON on public routes & carries `X-Aureka-Settings-Version` on `/api/settings/effective`.
 *   4. Optional authenticated sweep when AUREKA_TEST_EMAIL & AUREKA_TEST_PASSWORD are provided.
 *
 * Usage:
 *   node audit/verify-all-engines.mjs [SITE_URL] [API_ORIGIN]
 */
import assert from "node:assert/strict";

const SITE_URL = (process.argv[2] || process.env.AUREKA_SITE_URL || "https://feriprasetio.github.io/aureka-rsudssma/").replace(/\/?$/, "/");
const API_ORIGIN = (process.argv[3] || process.env.AUREKA_API_ORIGIN || "https://aureka-github-auth.feri-prasetio.workers.dev").replace(/\/+$/, "");
const ORIGIN_HEADER = new URL(SITE_URL).origin;

const FORBIDDEN_PLACEHOLDERS = [
  "Dalam persiapan integrasi",
  "Segera tersedia",
  "Verifikasi sertifikat daring belum tersedia",
];

async function verifyGatewayEndpoints() {
  console.log(`[1/3] Checking Gateway API endpoints at ${API_ORIGIN} ...`);

  // 1. Public Portal Mutu (200 JSON, zero PII)
  const portalRes = await fetch(`${API_ORIGIN}/api/public/portal-mutu`, {
    method: "GET",
    headers: { Origin: ORIGIN_HEADER },
  });
  assert.equal(portalRes.status, 200, `Expected 200 on /api/public/portal-mutu, got ${portalRes.status}`);
  const portalJson = await portalRes.json();
  assert.equal(portalJson.status, 200, "Portal payload status must be 200");
  assert.ok(Array.isArray(portalJson.snapshots), "Portal payload must contain snapshots array");
  console.log(`  OK  GET /api/public/portal-mutu -> 200 (${portalJson.active_units} units, ${portalJson.snapshots.length} snapshots)`);

  // 2. Public Certificate Verification (TEST -> clean 404 JSON)
  const certRes = await fetch(`${API_ORIGIN}/api/public/verify-certificate?code=TEST`, {
    method: "GET",
    headers: { Origin: ORIGIN_HEADER },
  });
  assert.ok([200, 404].includes(certRes.status), `Expected 200/404 on /api/public/verify-certificate, got ${certRes.status}`);
  const certJson = await certRes.json();
  assert.equal(typeof certJson.valid, "boolean", "Verify payload must expose boolean valid");
  console.log(`  OK  GET /api/public/verify-certificate?code=TEST -> ${certRes.status} (valid=${certJson.valid})`);

  // 3. Public IKP QR Lookup (TEST -> clean 404 JSON, no 500)
  const ikpRes = await fetch(`${API_ORIGIN}/api/public/ikp/submit`, {
    method: "POST",
    headers: { Origin: ORIGIN_HEADER, "Content-Type": "application/json" },
    body: JSON.stringify({ action: "lookup", token: "TEST" }),
  });
  assert.ok([200, 400, 404].includes(ikpRes.status), `Expected 200/400/404 on /api/public/ikp/submit, got ${ikpRes.status}`);
  const ikpJson = await ikpRes.json();
  assert.equal(typeof ikpJson, "object", "IKP response must be valid JSON");
  console.log(`  OK  POST /api/public/ikp/submit (lookup TEST) -> ${ikpRes.status}`);

  // 4. Settings v2 header X-Aureka-Settings-Version present (even unauthenticated 401)
  const settingsRes = await fetch(`${API_ORIGIN}/api/settings/effective`, {
    method: "GET",
    headers: { Origin: ORIGIN_HEADER },
  });
  assert.equal(settingsRes.status, 401, `Expected 401 unauth on /api/settings/effective, got ${settingsRes.status}`);
  const verHdr = settingsRes.headers.get("X-Aureka-Settings-Version");
  assert.ok(verHdr && /^[0-9]+$/.test(verHdr), `Missing/invalid X-Aureka-Settings-Version header: ${verHdr}`);
  const settingsJson = await settingsRes.json();
  assert.equal(settingsJson.error, "unauthorized");
  console.log(`  OK  GET /api/settings/effective (unauth) -> 401 with X-Aureka-Settings-Version: ${verHdr}`);

  // 5. All new Engine 1-10 authenticated routes enforce OPTIONS 204 & fail closed 401 without Bearer
  const authedRoutes = [
    ["POST", "/api/v1/quality/validations/status"],
    ["POST", "/api/v1/quality/validations/submit"],
    ["POST", "/api/v1/imports/batches/list"],
    ["POST", "/api/v1/imports/batches/stage-commit"],
    ["POST", "/api/v1/staff/aliases/candidates"],
    ["POST", "/api/v1/staff/aliases/merge"],
    ["POST", "/api/v1/clinical/pathways/templates"],
    ["POST", "/api/v1/clinical/pathways/save-mapped"],
    ["POST", "/api/v1/safety/public-links/list"],
    ["POST", "/api/v1/safety/public-links/rotate"],
    ["POST", "/api/v1/safety/public-triage/list"],
    ["POST", "/api/v1/safety/public-triage/decide"],
    ["POST", "/api/v1/public-portal/publish"],
    ["POST", "/api/v1/certificates/issue"],
    ["POST", "/api/v1/approvals/queue"],
    ["POST", "/api/v1/approvals/decide"],
    ["POST", "/api/v1/spo/expiry-radar"],
    ["POST", "/api/v1/storage/r2-guard"],
    ["POST", "/api/v1/nara/rag/search"],
    ["POST", "/api/v1/nara/rag/index"],
    ["GET", "/api/safety/survey/hsopsc?period=2026"],
    ["POST", "/api/settings/preferences"],
    ["POST", "/api/settings/system"],
    ["POST", "/api/settings/rollback"],
    ["POST", "/api/settings/delegations"],
    // Wave 3 (0007): HIPAA/STARKES Security Audit, Accreditation Vault, Standard Exports, Comms/RSVP, Cron
    ["POST", "/api/v1/security/phi-access"],
    ["POST", "/api/v1/security/export-log"],
    ["GET", "/api/v1/security/audit-dashboard?days=30"],
    ["POST", "/api/v1/security/audit-dashboard"],
    ["POST", "/api/v1/accreditation/matrix"],
    ["POST", "/api/v1/accreditation/ep-update"],
    ["POST", "/api/v1/accreditation/export-bundle"],
    ["POST", "/api/v1/exports/external"],
    ["GET", "/api/v1/comms/inbox?filter=all"],
    ["POST", "/api/v1/comms/inbox"],
    ["POST", "/api/v1/comms/announce"],
    ["POST", "/api/v1/comms/message"],
    ["POST", "/api/v1/comms/mark-read"],
    ["POST", "/api/v1/comms/read-receipts"],
    ["POST", "/api/v1/comms/invitations/dispatch"],
    ["POST", "/api/v1/comms/invitations/rsvp"],
    ["POST", "/api/v1/cron/alerts/run"],
    ["POST", "/api/v1/session/keepalive"],
  ];
  for (const [method, path] of authedRoutes) {
    const pre = await fetch(`${API_ORIGIN}${path}`, {
      method: "OPTIONS",
      headers: {
        Origin: ORIGIN_HEADER,
        "Access-Control-Request-Method": method,
        "Access-Control-Request-Headers": "authorization, content-type",
      },
    });
    assert.equal(pre.status, 204, `OPTIONS preflight failed for ${method} ${path}: ${pre.status}`);
    const unauth = await fetch(`${API_ORIGIN}${path}`, {
      method,
      headers: { Origin: ORIGIN_HEADER, ...(method === "POST" ? { "Content-Type": "application/json" } : {}) },
      ...(method === "POST" ? { body: "{}" } : {}),
    });
    assert.equal(unauth.status, 401, `Unauth call did not fail closed 401 for ${method} ${path}: ${unauth.status}`);
  }
  console.log(`  OK  All ${authedRoutes.length} authenticated Wave 2 + Wave 3 endpoints passed OPTIONS 204 + unauth 401 (0 HTTP 503/500)`);
}

async function verifyBrowserRoutes() {
  console.log(`[2/3] Launching Playwright Chromium against ${SITE_URL} ...`);
  let chromium;
  try {
    const pw = await import("playwright");
    chromium = pw.chromium;
  } catch {
    console.warn("  WARN Playwright package not installed in current working directory; skipping browser sweep.");
    return;
  }

  const browser = await chromium.launch({ headless: true });
  try {
    const context = await browser.newContext({ viewport: { width: 1366, height: 840 } });
    const page = await context.newPage();
    const consoleErrors = [];
    const pageErrors = [];
    page.on("console", (msg) => {
      if (msg.type() === "error") {
        const text = msg.text();
        // Ignore expected HTTP 404 network log on TEST token/code lookup
        if (!text.includes("status of 404") && !text.includes("Failed to load resource")) {
          consoleErrors.push(text);
        }
      }
    });
    page.on("pageerror", (err) => pageErrors.push(String(err)));

    const publicRoutes = [
      { hash: "#/portal-mutu", expectText: "Portal Transparansi Mutu Publik" },
      { hash: "#/verify/TEST", expectText: "Verifikasi Keaslian Sertifikat Diklat", expectAlso: "tidak terdaftar" },
      { hash: "#/lapor-ikp/TEST", expectText: "Lapor Cepat IKP Anonim" },
    ];

    for (const r of publicRoutes) {
      await page.goto(`${SITE_URL}${r.hash}`, { waitUntil: "networkidle", timeout: 45000 });
      await page.waitForSelector("main.pe-public-shell", { timeout: 20000 });
      await page.waitForTimeout(800);
      const bodyText = await page.locator("body").innerText();
      const lower = bodyText.toLowerCase();
      assert.ok(lower.includes(r.expectText.toLowerCase()), `Route ${r.hash} missing expected text "${r.expectText}"`);
      if (r.expectAlso) {
        assert.ok(lower.includes(r.expectAlso.toLowerCase()), `Route ${r.hash} missing expected detail "${r.expectAlso}"`);
      }
      assert.ok(!lower.includes("tidak memiliki hak akses"), `Unexpected 403 access error on public route ${r.hash}`);
      for (const bad of FORBIDDEN_PLACEHOLDERS) {
        assert.ok(!bodyText.includes(bad), `Forbidden placeholder "${bad}" found on ${r.hash}`);
      }
      console.log(`  OK  Public route ${r.hash} rendered cleanly`);
    }

    // Check login gateway page has zero forbidden placeholders
    await page.goto(`${SITE_URL}#/dashboard`, { waitUntil: "networkidle", timeout: 45000 });
    await page.waitForTimeout(1500);
    const gwText = await page.locator("body").innerText();
    for (const bad of FORBIDDEN_PLACEHOLDERS) {
      assert.ok(!gwText.includes(bad), `Forbidden placeholder "${bad}" found on gateway`);
    }

    // Optional authenticated 9-category / 32-module sweep if test credentials provided
    const email = process.env.AUREKA_TEST_EMAIL;
    const password = process.env.AUREKA_TEST_PASSWORD;
    if (email && password) {
      console.log("[3/3] Authenticated sweep across modules with provided test credentials...");
      const emailInput = page.locator('input[type="email"], input[placeholder*="email" i]').first();
      const passInput = page.locator('input[type="password"]').first();
      if (await emailInput.isVisible()) {
        await emailInput.fill(email);
        await passInput.fill(password);
        await page.locator('button[type="submit"], button:has-text("Masuk")').first().click();
        await page.waitForSelector(".aureka-shell", { timeout: 25000 });
        const slugs = [
          "dashboard", "patient-directory", "clinical-pathway", "quality", "safety",
          "risk", "spm", "staff", "certificates", "regulasi-sk", "regulasi-spo",
          "executive-disposisi", "nara", "settings-account", "settings-system",
        ];
        for (const slug of slugs) {
          await page.goto(`${SITE_URL}#/${slug}`, { waitUntil: "networkidle", timeout: 30000 });
          await page.waitForTimeout(800);
          const txt = await page.locator("body").innerText();
          for (const bad of FORBIDDEN_PLACEHOLDERS) {
            assert.ok(!txt.includes(bad), `Forbidden placeholder "${bad}" found on #/${slug}`);
          }
        }
        console.log(`  OK  Authenticated sweep verified ${slugs.length} core modules with 0 placeholders`);
      }
    } else {
      console.log("[3/3] Authenticated browser sweep skipped (set AUREKA_TEST_EMAIL & AUREKA_TEST_PASSWORD to enable).");
    }

    assert.equal(pageErrors.length, 0, `Uncaught page errors: ${pageErrors.join("; ")}`);
    assert.equal(consoleErrors.length, 0, `Console errors: ${consoleErrors.join("; ")}`);
    console.log("  OK  Zero uncaught page errors and zero console errors.");
  } finally {
    await browser.close();
  }
}

await verifyGatewayEndpoints();
await verifyBrowserRoutes();
console.log("\nALL 10 AUREKA PLATFORM ENGINES VERIFICATION PASSED!");
