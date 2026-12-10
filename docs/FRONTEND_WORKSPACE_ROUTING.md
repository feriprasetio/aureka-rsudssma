# Frontend routing checkpoint (development only)

The Leptos shell now exposes the twelve active source module roots and consumes the existing source-parity Rust hash resolver. Legacy hash aliases respect the corresponding module and section; reload and browser history use the URL rather than an in-memory menu selection. Separate local fixture anchors preserve the existing calculator and form entry point. A fixture is linked only when it is related to the resolved section. A recognized route is not a claim of production module completion or data access.

Covered by `audit/browser-preview.mjs`: module selection and active state, navigation to the independent Clinical Pathway fixture, browser history, legacy CP analysis alias and reload, and return to the dashboard. Existing browser tests continue to check calculators, forms, width, themes and the synthetic adapter. No secrets, patient data, or provider configuration are involved.

Remaining frontend gates: real, authorization-backed screens and business workflows for all active modules; visual parity with the prior application including mobile navigation and dashboard; NARA integration and maskot; production-safe document transfers; functional/accessibility/performance parity; and approved release. No Cloudflare Pages or Worker deployment is run by this checkpoint.
