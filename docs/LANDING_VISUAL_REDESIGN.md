# Public landing visual redesign — v6 minimal

Owner direction 2026-12-14 supersedes the v4 public-specific palette and v5 public catalogue on the landing page. Render only the existing full AUREKA logo, approved NARA WebP portrait, a single access action and institutional footer. Keep the existing login route and session policy. Remove INM, incident/risk charts, certificate placeholder and local guide from this entry surface; do not delete their internal modules or data. Official publication obligations must be met separately where applicable.

All entry surfaces use existing Alkadrie, Minimalis and Modern tokens and independent light/dark/system modes. Theme selectors remain available before login. The original logo and NARA occupy separate normal-flow grid cells; no external animations or dependencies. Finite CSS motion respects reduced motion. Existing managed authentication is restyled only; Supabase provider migration remains separate and unverified.

Verification: browser test expectations updated for the owner-approved landing change, including 45 viewport/theme/mode combinations, absence of legacy entry content, logo/portrait separation, no overflow and no extra local-interaction network requests. CI/build/browser execution has not been verified at authoring time. No release or production authorization claimed.
