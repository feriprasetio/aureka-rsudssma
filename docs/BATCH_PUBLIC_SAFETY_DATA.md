# Batch public/safety/data migration

- Public portal preview renders the Rust publication and feed projections using clearly labelled synthetic inputs. INM, KP and Manrisk tabs are interactive; certificate verification explicitly unavailable. No actual feed requests.
- Safety culture aggregation is internal only. Source-compatible suppression for both respondent and valid rating counts. Differential scope is governed numeric and numeric-string inputs and lexical synthetic labels; arbitrary JS coercion and locale ordering are not fully ported.
- Source snapshot guard validates 13 profiles, bounded 400-record pages, validated status, review arrays, duplicate identities, completeness, and stable before/after fingerprints. It retains record IDs in memory only; actual source reader, row hydration, trusted time, authorization and database integration are not implemented.
- No clinical records, production database, service-role credentials or deployment used. The batch is not completion of any full phase. CI tests run together; do not merge until required checks pass.
