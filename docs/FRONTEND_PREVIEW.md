# Leptos synthetic preview

The browser runs the same bounded pure Rust calculation contract as the local HTTP calculator, compiled to WASM. Seven working synthetic calculators, twelve source module labels explicitly unavailable, three themes and light/dark/system mode. No login, real records, network calculation calls, persistence, storage or production deployment. JSON editing is a development interface, not a replacement for AUREKA's business forms. Theme colors and layout are new development defaults; source visual parity, accessibility certification and physical device testing remain outstanding.

Build with `cd apps/web && trunk build --release --locked`. Serve the distribution locally. The browser test uses synthetic inputs exclusively. The shared evaluator preserves the existing HTTP input/output semantics; the clinical engines are unchanged.
