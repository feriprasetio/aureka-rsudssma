# Temporary GitHub Pages synthetic preview

Source snapshot: f2148f50eae10dfea919aaf04bb817b7322eaaa7. Dedicated branch: `preview/github-pages`.
Target: https://feriprasetio.github.io/aureka-rsudssma/

Not a production release. No real credentials, clinical data, database connection or external AI. Existing production site remains untouched. Cloudflare Pages settings and production API deployment are unchanged. The public preview has no native or staging session UI; no API origin is compiled in. GitHub Pages cannot enforce Cloudflare HTTP headers; the supported CSP directives are emitted as an early HTML meta tag and tested on the exact public project origin. This is not equivalent to production HTTP header protection.

## Enable once in repository settings
1. Settings > Pages > Build and deployment > Source: GitHub Actions.
2. Settings > Environments > github-pages: allow only branch `preview/github-pages` (selected branches); keep any approval protections. If the environment does not exist, create it.
3. Settings > Secrets and variables > Actions > Variables: create repository variable `AUREKA_GITHUB_PREVIEW_ENABLED` with value `1` only after reviewing the build evidence. This is not a secret.
4. Push an approved new commit to this dedicated branch (e.g. update this handoff) to run the workflow. No main merge is necessary. Deployment depends on all preview checks succeeding. A workflow_dispatch button may not be available until the workflow exists on the default branch; use a branch push instead.
5. Confirm successful deploy job and open the URL. Do not connect a production custom domain or backend to this public site.

To disable, remove the repository variable and unpublish GitHub Pages in Settings. A removed variable alone does not unpublish an existing site. No changes to the legacy hospital system.
