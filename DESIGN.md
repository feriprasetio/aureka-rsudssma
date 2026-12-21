# AUREKA: design contract for Rust migration

Adapted from source DESIGN.md at candidate commit `d25b6a335add22456e0f4bfc931d59f083d61952` (blob `1f4bbd666ae2a6943f89434c5ebed5cac4ded9a2`). This is a preservation contract, not a redesign or a claim that the current Rust preview meets it. Changes to design direction require owner approval.

## Appearance
- Default Alkadrie (institutional green/gold); Minimalis (solid white/monochrome); Modern (navy/blue). Independent Terang/Gelap/Sistem preferences. Preserve `aureka-theme` and `aureka-mode-preference` localStorage semantics and apply before first paint; migrate legacy modes safely.
- Structured Shell, Cardless Content: separate solid header and permanent sidebar, calm canvas, transparent KPI/data panels, soft nested controls. Form/input/dialog/menu/confirmation surfaces must retain boundaries. NARA surfaces excluded from global redesign.
- Pure CSS, one shared token system and one terminal shared surface policy; no random override sheets. Current `apps/web/palette.css` and `apps/web/style.css` are partial preview implementations, not final design evidence.
- Corak Insang only behind the user profile in the header; theme-sensitive thin motif; no geometry, focus or text interference. Hide if profile absent or forced colors. No decorative KPI/canvas motifs.
- Plus Jakarta Sans, tabular figures; minimum text 11px, table/form 13–15px, mobile input 16px. WCAG normal text at least 4.5:1 and large text 3:1 in all themes. Clinical status colors and risk matrix retain meaning.
- Controls radius 10–12px, popups 16–20px; no decorative shadows on panels/KPIs. Sentence case; no emoji in UI, arrows only for real direction, empty cells use hyphen.
- Permanent desktop/tablet sidebar for widths >768px, mobile Material 3 bottom dock and bottom sheet at <=768px; single shared route/access registry. Respect safe-area, keyboard, gestures and reduced motion. Touch targets >=48px on mobile, >=44px on wider tablet.
- Forms support source interaction patterns (Enter advances, Ctrl+S saves, repeat entry where supported), explicit loading/empty/error states and contextual next action. Preserve CP detail back-navigation, no cross-diagnosis state bleed.
- Preserve NARA’s active UI and approved asset contract; a model file and generator test alone do not prove a live 3D loader. Do not revive inactive viewers or change NARA independently.

## Workspace design v2 (owner-approved, 2026-12-17)
- The owner approved adopting the `/design-preview/` structure for the main workspace: light sidebar with uppercase section labels and a soft accent active state, solid sticky header with quiet controls, flat bordered KPI and list cards (no shadows; this supersedes the transparent-KPI rule of Cardless Content for the dashboard), two-column KPI grid on phones, and a compact phone header. Implemented as one section at the end of `apps/web/style.css` using the existing palette tokens; palette, routes, preferences and target sizes are unchanged.

## Workspace header

The Rust workspace header follows the legacy single-row arrangement on desktop and phones. Keep the AUREKA wordmark visible, place workspace navigation search in the header, and group the existing display controls under one Tampilan disclosure. Show the dashboard-only preview notice with the page content.

## Public landing

The explicit `#landing` route uses the public AUREKA layout with a wordmark, public section navigation, a one-click moon/sun mode toggle, and the Masuk ke AUREKA action. The read-only GitHub build opens the landing page by default and labels its dashboard action Lihat pratinjau. The public navigation moves to the bottom dock on phones. The public indicator catalog uses the canonical indicator names and codes. Public sections link to existing destinations. The dashboard-only release keeps session entry and live data unavailable.

## Acceptance
Verify actual source versus target route/role/workspace behavior, responsive layouts, theme/mode preferences, contrast, typography, keyboard and accessible focus, screenshots and browser interactions. Synthetic preview does not establish full operational parity.
