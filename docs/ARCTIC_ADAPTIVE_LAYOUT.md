# Arctic adaptive layout — implementation increment

Baseline: main c7f3985f8ba6b18b6b845723a01bc6a18981e6c1. Preserve all canonical eight categories, seventeen destinations, three shortcuts, existing route/section aliases, role and backend policies, theme palettes and persisted preference keys.

## Implemented
- One consolidated shell geometry for left/right/top/bottom, expanded/compact/hidden and optional dock. 68px true compact rail on desktop, one-row horizontal category strip, existing phone four categories + Lainnya. Native disclosure panels, Escape and focus return.
- Shared workspace header/breadcrumb and horizontally scrollable tab strip with active-tab reveal and scroll controls. Retains existing section links.
- CSS presentation tokens for text sizing (no zoom), density, table padding, layout spacing, responsive containers, wide/focused reading, table scroll, form controls, print isolation. Existing theme palette is unchanged.
- Browser tests for 36 viewport/position/mode combinations, canonical link count, compact rail, Escape, existing routes and appearance persistence. No fake success, no changes to clinical data.

## Acceptance limitations
This is a common layout increment, not pixel-level legacy parity nor every individual workflow redesigned. Production auth/public/lab separation requires verified release and server authorization, not a CSS concealment. Existing synthetic warnings remain. No new data workflows, no production deployment, no changes to data storage. Per-screen accessibility, complete legacy inventory, authorized role tests, real device performance, dirty-form protections and manual UAT remain release gates.
