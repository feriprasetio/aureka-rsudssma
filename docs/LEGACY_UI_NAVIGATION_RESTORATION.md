# Legacy AUREKA UI/navigation restoration — candidate

Source of truth: feriprasetio/AUREKA-Hospital-Quality-Intelligence at d25b6a335add22456e0f4bfc931d59f083d61952, lib/aureka/module-registry.ts and ArcticCategoryNavigation.tsx. This change rejects the proposed six-category redesign.

- Restores eight original categories and seventeen original category destinations, plus explicit NARA, Analitik Rumah Sakit and Program & RTL shortcuts; no existing implemented route is deleted.
- Preserves independent Rust workspace routes, legacy hash bookmarks, existing theme tokens and synthetic warnings. Laboratory links are separated in a disclosure, not represented as production features.
- Responsive native disclosures and pill navigation preserve semantics. This is a first presentation parity increment, not a claim of pixel-level parity, role-filtered production navigation, or complete legacy workflow migration.
- Remaining release gates: locked Rust/WASM build and browser regression, source navigation/role parity, all legacy screen/subtab/action inventory, exact Arctic visuals and mobile preferences, authenticated API/authorization, real device UAT. No database, permissions or deployment changed.

Second increment: source Arctic SVG category glyphs, source short labels, and the four-primary-category + Lainnya phone dock with the same canonical links. The phone sheet closes on route changes or Escape. Old slashless CP detail links are recognized. Browser regression now asserts five phone controls and category selection. Exact production UAT and the legacy's full pin/skills menu are still separate acceptance work.
