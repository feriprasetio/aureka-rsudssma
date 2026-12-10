# Clinical Pathway workspace slice

Uses two hard-coded synthetic aggregate fixtures only. The existing Rust engine computes INM PPA, required-component completeness, and episode compliance. List, detail, return to the list, browser history, reload, and unknown diagnosis are exercised in Chromium. There is no patient input, attempt to read data, write, publication, or server dependency. The earlier editable calculator remains separate.

This validates navigation and the selected aggregate rendering, not official clinical decisions, real diagnosis cohorts, data storage/auth, backend end-to-end parity, or release readiness. The next gate is validated synthetic contract fixtures from the approved API adapter with distinct diagnosis keys and an explicit stale-result isolation check after requests become asynchronous. Real case data is not needed for this gate.
