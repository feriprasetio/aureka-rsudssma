# Legacy logbook migration bridge

2026-12-11. Sixteen source-specific validation routines are retained as read-only, invoker-security Neon preparation functions; Rust owns actor authorization, locking, dispatch and atomic persistence. No production grants or deployment. Apply SQL candidate parts 1–4 in order. Never expose raw preparation envelopes or log patient payloads. Verify compilation, source/target types, RLS, concurrency and differential parity before activation.

Ledger: 203/359 candidate routine mappings, including 16 hybrid candidates. All 22 legacy importers have candidate implementations: six direct Rust adapters and sixteen transitional Rust–Neon adapters. The latter are not pure Rust conversions. 156 source routines remain unmapped; full Rust validation and production integration remain pending. No manual builds or tests were run.
