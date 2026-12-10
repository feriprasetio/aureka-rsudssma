# Quality browser/native integration test entry point

No service is deployed. This is a build-gated bridge for one ephemeral synthetic integration run. The production build does not compile the bridge. The test build uses only an exact HTTP loopback frontend, `?quality-ci=1`, and one reserved same-origin path intercepted by Playwright. It sends no browser credentials. The browser never learns the backend harness URL. No Worker's business HTTP route is exposed or enabled by this branch.

The backend response must be a JSON success envelope with outer `room_id:30, year:2027` and three independently scoped objects: `profiles`, `month_counts`, and `reporting_status`. The frontend validates both the envelope and nested room/year before any display, and fails closed without falling back to fixtures when the active integration request is malformed or unavailable.

To run after the ephemeral native-to-Postgres harness publishes its actual loopback listener and synthetic fixture:

1. Build with `cd apps/web && trunk build --release --locked --features quality-ci`; serve `dist` on one OS-selected IPv4 loopback port.
2. Start the independently provided synthetic native HTTP harness on a separate IPv4 loopback port. No production database or credentials.
3. Use the same checksum-pinned tooling as the existing Rust Foundation workflow. In the temporary Playwright install directory, set `AUREKA_QUALITY_BROWSER_FRONTEND_URL` to the static frontend URL and `AUREKA_QUALITY_BROWSER_HARNESS_URL` to the full actual ephemeral harness GET URL (room 30 / 2027 fixture). Run `node browser-quality-ci.mjs`, copying the test driver beside its Playwright installation.
4. The driver forwards one reserved browser request to the real harness and checks exact displayed profile codes and projected counts/status; no mocked response is inserted. It separately proves the fixture mode sends zero harness requests.

The independent PR check compiles/lints the feature and checks runner syntax. The normal Chromium regression checks wrong outer scope and proves that even an explicit CI query never activates the bridge in a normal build. Actual browser-to-native run remains pending until the verified HTTP harness is available.

## Integrated execution candidate

The authorized-quality CI job now builds the test-only frontend, starts a static server on an OS-selected IPv4 loopback port, and runs the ignored native browser test. That test starts its own ephemeral HTTP listener with the existing disposable PostgreSQL runtime role. A synthetic signed token is supplied only to the Node test driver, which authenticates the forwarded request; Chromium never receives the token and sends neither a cookie nor an Authorization header. Existing eight native permission tests remain independent. Both listener and credentials are fixture-only. No browser result is claimed before the integrated CI succeeds.
