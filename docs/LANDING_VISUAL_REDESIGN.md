# Public landing visual redesign

This checkpoint changes the actual Rust/Leptos public landing and its stylesheet, not the login or private workspace. The split accent hero contains an explicitly labeled catalogue index (13 indicators, five incident categories, 5 × 5 matrix), not invented performance values. Four numbered service tiles replace the previous flat tab row. The indicator catalogue uses compact two-column cards, a separate availability field and a single-column mobile layout. Search, filters, detail, focus navigation, incident chart, heatmap, certificate availability, and staff entry remain intact.

Existing theme tokens are reused; no asset, font, dependency, live request, database call, chart publication or auth change is introduced. Browser regression adds responsive hero column checks, catalogue-index and service-tile checks, and touch-target validation. Verify exact-artifact CI and public visual readback before claiming deployment.
