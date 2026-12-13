# Blueprint v3.0.0 non-login evidence

Review baseline `683584f` follows the public entry, workspace redesign and
Universal Import CSV preflight merges. The migration and parity ledgers retain
the approved legacy reference. The production release gates still apply.

| Backlog | Evidence at this checkpoint | Remaining acceptance |
| --- | --- | --- |
| A00 | Compared current main, its recent PR history, exact-SHA CI, and the migration ledgers. | Finish effective legacy object mapping and independent production reconciliation. |
| A03 | Read-only Cloudflare inventory shows one Worker and no D1 binding on the AUREKA Worker. | Verify the deployable release identity, routes, bindings and rollback in the controlled release. |
| A04 | Existing source route, access navigation and CP regression suites. | Real operational role/unit and navigation acceptance. |
| A05 | Existing synthetic schema and catalog verification. | Reconcile effective production objects, authorized scope and migrated records. |
| A06–A10 | Existing hosted unavailable states, parity suites and workspace candidates. | Wire and verify each protected operational adapter with its existing authorization and approved records. Full parity is open. |
| A11 | PR #170 adds bounded, local CSV structural preflight. Workbook inspection is also local. | Approved schema mapping, dry-run results, idempotent persistence, recovery and operational throughput. |
| A12 | PR #166 adds domain-specific empty workspace layouts. | Complete per-module adaptive, keyboard and assistive-technology review on the actual app. |
| A13, LP-21 | Neon reports one active read/write compute with a 0.25–2 CU autoscaling range and suspend timeout set to zero. Its consumption API rejected the seven-day request at the plan gate. Cloudflare reports an AUREKA D1 database with zero tables and zero D1 bindings on the Worker. The existing Worker recorded 17 requests, zero errors and zero subrequests during Dec 6–12 UTC. Serve the static chart snapshot without a D1 dependency. | Obtain CU-hours, wakeups, queries, egress and representative public traffic before tuning compute or proposing a D1 read model. |
| A14, LP-12 | Public charts use an embedded snapshot with no idle polling. | Authoritative cache expiry, invalidation and revocation tests before publishing a populated snapshot. |
| A15 | R2 managed public access is off, with zero custom domains and one enabled lifecycle rule for incomplete multipart uploads. | Verify upload and retrieval scope, record retention, orphan handling and rollback with approved objects. |
| A16 | Cloudflare inventory shows zero dedicated NARA or PMKP report Hyperdrive bindings on the running Worker. Existing candidates remain gated. | Validate approved aggregate inputs, budget, read-only dry run, scheduled delivery and recovery. |
| A17 | Release guard and synthetic verification remain in force. | Close all applicable release evidence and review the exact artifacts before production activation. |
| LP-01–LP-07 | Existing public shell and the 13 official INM entries. The filter now shares one derived result between the list, count and empty state. | Approved INM values and trends, source verification and entry performance budget. |
| LP-08, LP-09, LP-11, LP-18 | The build validates the incident/risk artifact against the shared Rust projection before embedding canonical bytes. Hosted preview tooling still requires null charts. | Approve publisher, source periods, matrix version, cross-snapshot privacy, publishing and withdrawal. |
| LP-10 | Public certificate tab explains the unavailable register. | Verify approved registry contract and approved public fields before connecting it. |
| LP-13 | The filter computes a single pass over the 13 indicators per query or group update. | Measure transfer size and interaction latency on representative devices and networks. |
| LP-19 | Existing responsive public browser suite. | Confirm current public rendering and complete keyboard, contrast and assistive-technology acceptance. |
| LP-20 | CI builds and release budgets provide synthetic evidence. | Run exact-artifact public load and cost measurements. |

A01, A02 and LP-14–LP-17 are outside this checkpoint. Protected live acceptance
that depends on those items remains open. Provider configuration was inspected
read-only. Populated chart publication and production cutover require separate
approval.

Open source-projection review is tracked in
[PR #172](https://github.com/feriprasetio/aureka-rsudssma/pull/172),
offline NARA guidance in
[PR #173](https://github.com/feriprasetio/aureka-rsudssma/pull/173), and
residual-matrix review in
[PR #175](https://github.com/feriprasetio/aureka-rsudssma/pull/175).
