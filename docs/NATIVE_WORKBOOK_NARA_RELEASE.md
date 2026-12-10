# Native workbook, NARA artifacts and release preparation

The native workbook inspector accepts local XLSX files only, checks compressed/expanded sizes, archive paths and entry count, rejects macros and external workbook links, and streams worksheet cells with Calamine. It outputs only counts, dimensions and the source filename hint. No cell values, patient records, file names, sheet names or uploads appear in the report. Use synthetic fixtures and trusted local files; this is not a full hostile-document sandbox, import commit, formula evaluation or clinical mapping. The package is native-only, not a browser dependency.

The NARA parser converts the source Markdown table and validated chart specification into Rust structured artifacts. No AI provider, model credentials, conversation history, attachment upload, live data, tool invocation or authorization is implemented. Source differential fixtures use governed synthetic inputs; arbitrary JavaScript coercion and UTF-16 truncation are not guaranteed.

Cloudflare Pages static distribution includes security headers via Trunk copy-file. These are preparatory, not a production deployment. Content Security Policy requires verified handling of generated WASM loader scripts; do not weaken it to claim readiness. Static assets must be verified against the 25 MiB per-file limit. The native workbook utility remains offline; the intended production backend is the Cloudflare Rust Worker. The native API is a temporary test harness. Production deployment requires approval and all release gates (functional parity, RLS, data reconciliation, performance, rollback, UAT). This workbook batch does not change DNS, Cloudflare account settings, or production data. See PRODUCTION_ONLY_CONSOLIDATION.md for separately recorded infrastructure changes.

References:
- https://docs.rs/calamine/latest/calamine/
- https://developers.cloudflare.com/pages/configuration/headers/
- https://developers.cloudflare.com/pages/platform/limits/
