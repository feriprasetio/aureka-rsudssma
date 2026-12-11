# Frontend performance audit — 2026-12-11
Reviewed source baseline 3214c5f3abdee50c3b8a99e2e9d42dd0253f4021. No production browser SLA can be asserted: Cloudflare Pages still serves a maintenance deployment. No release flags changed.

## Verified prior build size
Artifact 16513522637, workflow 48765085298, candidate 8e880e3c972231eee715bd56ae2d256f613f06d4:
- WASM 5,144,427 bytes raw / 1,706,118 bytes gzip (local gzip measurement).
- JS glue 43,800 bytes raw / 7,777 gzip.
- CSS 21,280 bytes raw combined. GLB 93,216 bytes; lazy loaded by user interaction.
- Trunk output includes modulepreload for JS and preload for WASM. The former header file had no explicit Cache-Control for fingerprinted assets.

## Changes in this candidate
- Exact fingerprinted JS/WASM/CSS URLs use one-year immutable cache. HTML and mutable asset paths must revalidate; no API or patient data caching.
- NARA mascot schedules 200 ms animation callbacks only during explicit playback and cleans up when paused or unmounted.
- NARA artifact parsing happens on explicit submit/reset, not table/summary switch. Only selected table rows are cloned. Conversation search copies titles/IDs rather than all messages.
- Monthly quality filter updates only count/report projections; profile DOM remains stable instead of rebuilding the entire view.
- CI records compressed bundle sizes, cold/warm startup, FCP/LCP, long tasks, hidden DOM size, hash navigation and idle mascot timer. Three synthetic mobile samples; 6.5 MB raw / 2.25 MB gzip WASM budgets prevent large regressions. Warm WASM cache tested using local server with actual generated header rules.
- Local Chromium navigation denied by environment (ERR_BLOCKED_BY_ADMINISTRATOR); browser results must come from CI. No timing improvement claimed yet.

## Follow-up priorities
P0: production authenticated route correctness, actual Pages and API network timings; do not treat synthetic preview as operational.
P1: after PR 107 merged, added lazy first-visit laboratory mounting, memoized route resolution, deferred closed-search results and static normalized navigation index. Preserve calculator state and anchor navigation; synthetic browser checks added.
P1: profile large tables with real bounded synthetic dataset, compare keyed rows/pagination/windowing. The aggregate monthly-filter DOM stability regression is covered by the new benchmark.
P1: compare frontend-specific size profile (opt-level s/z, fat LTO) against cold startup, runtime calculations and numeric parity; do not assume smallest binary is fastest.
P2: move large XLSX/JSON compute off main thread only after measuring; maintain size guards and stale-result rejection; evaluate WASM splitting of calculator/workbook by feature rather than removing modules.
P2: per-route memory/long-task budgets, cancellation/timeouts for authenticated requests, end-to-end mobile interaction metrics and sustained navigation tests; never persist private payloads in browser cache.

## Measured candidate baseline before lazy mounting
CI run 48778766553, artifact 16520615260, candidate cd801b4906f12d6c79bdb0538819d64c6fdd55e1. Artifact SHA-256 verified: 600e157480d2b8b331f5f414ad3ef723d1e6553108c7b46736362440614cb9ee. Three synthetic mobile samples, median cold LCP 2640 ms, warm LCP 384 ms, route navigation 57 ms, warm WASM transfer 0, 862 DOM nodes including 483 hidden laboratory descendants and 206 hidden search descendants. WASM 5175059 raw, 1742577 gzip (Node default compression), 1145035 Brotli. These results are not production SLA or a controlled before/after comparison. Updated validator regenerates complete headers instead of stripping or ignoring rules.
