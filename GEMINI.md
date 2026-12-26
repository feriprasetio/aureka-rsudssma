# GEMINI.md — AUREKA RSUD SSMA Production Engineering & Vibe Coding Guardrails

Panduan kerja resmi untuk Google Antigravity / Gemini saat mengembangkan, mengaudit, atau men-deploy **AUREKA RSUD Sultan Syarif Mohamad Alkadrie (Rust + Leptos CSR + Cloudflare Workers + Neon PostgreSQL)**.

## 1. Arsitektur & Batasan Keras (Non-Negotiable)
- **Stack 3-Platform**: GitHub Pages (`apps/web`, Leptos `0.8.23` CSR, Trunk WASM) + Cloudflare Workers (`crates/aureka-worker` Rust Worker & `crates/github-auth-gateway/index.mjs` Gateway) + Neon PostgreSQL (`neondb`, `aws-ap-southeast-1`, least-privilege `aureka_worksheet_runtime` + RLS/FORCE RLS).
- **Rust Edition 2024 `--locked`**: Dilarang menambah crate baru atau mengubah `Cargo.lock` tanpa persetujuan eksplisit. Wajib `#![forbid(unsafe_code)]`, bebas `unwrap()` pada input HTTP/JSON/DOM, dan ukuran uncompressed Worker WASM ketat `< 3,000,000` bytes.
- **Opsi C Calm Minimalist UI & 3 Palet Resmi**:
  - **Alkadrie** (`#1E6B63` hijau/emas institusional), **Minimalis** (`#1D1D1F` monokrom bersih), **Modern** (`#1E56A0` biru/navy), masing-masing mendukung mode Terang/Gelap/Sistem.
  - Pure CSS modular (`palette.css`, `tokens.css`, `base.css`, `shell.css`, `modules.css`, `nara.css`, `typography.css`, `motion.css`).
  - Zero teks placeholder/dummy (`"Dalam persiapan integrasi"`, `"Segera tersedia"`), zero `backdrop-filter` pada `tr`/`td`, z-index toast (`260`) selalu di atas modal backdrop (`120`), mobile bottom dock `58px` pada layar `< 768px`, dan *non-destructive offline reconnect banner*.
  - Wajib lulus `python3 scripts/check_aureka_ui.py` (0 error CSS, 0 orphan class, 0 Leptos unbraced `>`/`>=`, API routes sinkron).

## 2. Keamanan Database Neon (`neondb`)
- Semua migrasi SQL (`db/neon/0004_*`, `db/neon/0005_*`, dst.) **100% aditif & idempoten**: gunakan `CREATE SCHEMA IF NOT EXISTS`, `CREATE TABLE IF NOT EXISTS`, `CREATE OR REPLACE FUNCTION`, `CREATE INDEX IF NOT EXISTS`, `ON CONFLICT DO NOTHING`.
- **DILARANG KERAS**: `DROP TABLE`, `DROP COLUMN`, `TRUNCATE`, atau mengubah tipe kolom yang sudah ada.
- Setiap tabel baru di `aureka_auth`, `aureka_quality`, `aureka_r2_quota`, dan `aureka_system` wajib mengaktifkan `ENABLE ROW LEVEL SECURITY` dan `FORCE ROW LEVEL SECURITY` + `REVOKE ALL FROM PUBLIC`.
- Setiap RPC `aureka_worksheets.rpc_*` menggunakan `SECURITY DEFINER`, `SET search_path = pg_catalog`, `REVOKE ALL FROM PUBLIC`, `GRANT EXECUTE TO aureka_worksheet_runtime`, serta verifikasi sesi fail-closed (`_actor_context(p_hash)`) untuk rute terautentikasi dan validasi token/rate-limit tanpa PII untuk rute publik (`rpc_public_*`).

## 3. Peta 10 Platform Engines (Migrasi `0005`)
1. **Validasi Bulanan, Rekonsiliasi & Lock Periode + 4 Unit Retensi (`R05, R16, R17, R38`)**: `rpc_monthly_validation_status`, `rpc_monthly_validation_submit`, `fn_effective_room_profiles`.
2. **Unified Import Center & Alias Merge SDM**: `rpc_import_batches_list`, `rpc_import_batch_stage_commit` (idempoten `file_sha256`), `rpc_staff_alias_candidates`, `rpc_staff_alias_merge`.
3. **QR Lapor IKP Anonim (`#/lapor-ikp/<token>`) + Triage KPRS**: `rpc_public_ikp_links_list`, `rpc_public_ikp_link_rotate`, `rpc_public_ikp_submit` (publik, rate-limited), `rpc_public_ikp_triage`.
4. **SOAP-to-CP Mapper eMesys (`crates/engine/src/soap_cp_mapper.rs`)**: Redaksi PII wajib → `"Pasien Anonim"`, segmentasi `H1..HN`, 4 arketipe, pemetaan BAGIAN A–D (`>= 85%` terisi, `= 100%` patuh), filter negasi `STOP`/`(-)`/`TUNDA` dengan pengecualian klinis *tunda antihipertensi* stroke akut, `rpc_cp_templates_list`, `rpc_cp_audit_save_mapped`.
5. **Auto-Certificate Engine + Verifikasi QR Publik (`#/verify/<code>`)**: `rpc_certificate_issue`, `rpc_public_certificate_verify` (publik, metadata non-sensitif).
6. **Controlled Document, E-Approval Berjenjang & R2 Guard**: `rpc_approval_queue_list`, `rpc_approval_decide` (Kabid → Direktur → Dewas), `rpc_spo_expiry_radar` (90 hari), `rpc_r2_quota_check_and_reserve` (`aureka_r2_quota.account_guard`).
7. **NARA AI RAG Pustaka RSUD SSMA**: `rpc_nara_rag_search`, `rpc_nara_document_index_chunk`, sitasi nomor dokumen SK/SPO/PPK wajib + kuota harian `aureka_automation.nara_daily_quota`.
8. **Portal Transparansi Mutu Publik (`#/portal-mutu`)**: `rpc_public_portal_get` (publik, agregat non-PII), `rpc_public_portal_publish`.
9. **Settings 3-Zona Final, Delegasi Plt/Cuti & Maintenance Mode**: `GET /api/settings/effective`, `POST /api/settings/{preferences,system,rollback,delegations}`, header `X-Aureka-Settings-Version`, sinkronisasi `BroadcastChannel("aureka-settings")`.
10. **PWA Mobile-First, Offline Resilience & HSOPSC 12 Dimensi**: `GET /api/safety/survey/hsopsc` (supresi anonimitas `n < 5`), bottom dock `58px`, *offline reconnect banner*, dan verifikasi otomatis `audit/verify-all-engines.mjs`.

## 4. Urutan Verifikasi & Deploy Wajib
1. Dry-run SQL idempoten (dua kali dalam transaksi rollback / Neon branch) sebelum apply ke `neondb`.
2. Jalankan:
   - `python3 scripts/check_aureka_ui.py`
   - `cargo fmt --all -- --check`
   - `cargo clippy --locked --workspace --all-targets -- -D warnings`
   - `cargo test --locked --workspace`
   - `cargo clippy --locked -p aureka-web --target wasm32-unknown-unknown --all-targets -- -D warnings`
   - `cargo clippy --locked -p aureka-web --target wasm32-unknown-unknown --features quality-ci --all-targets -- -D warnings`
   - `cargo clippy --manifest-path crates/aureka-worker/Cargo.toml --locked --target wasm32-unknown-unknown -- -D warnings`
   - `cargo test --manifest-path crates/aureka-worker/Cargo.toml --locked`
   - `node --test audit/github-auth-gateway.test.mjs audit/managed-auth-panel.test.mjs audit/pages-service-proxy.test.mjs`
3. Jangan push langsung ke `main`; buka PR, pastikan semua GitHub Actions hijau, lalu merge.
4. Pastikan `.github/workflows/github-pages-preview.yml` sukses dan gateway Worker terupdate, lalu jalankan `node audit/verify-all-engines.mjs`.
