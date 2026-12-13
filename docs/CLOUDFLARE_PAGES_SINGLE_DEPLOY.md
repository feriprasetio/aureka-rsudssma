# Cloudflare Pages single deployment hold

Target: https://aureka-rsudssma.pages.dev, project aureka-rsudssma, branch main.
Direct Upload only; keep Git integration and automated deploy disabled.
The dedicated root candidate workflow builds and packages without consuming a Pages deployment.
Never upload the GitHub Pages subpath artifact or a synthetic Neon fixture.

Before the first and only production upload:
- merge and verify Google login and application-session authorization; review production OAuth credentials and callback with the owner;
- run the root candidate workflow on main using the reviewed public Neon Auth URL;
- validate the artifact's commit, SHA-256, root asset paths, CSP, exact routes, service binding AUREKA_API, and browser regression;
- confirm via Cloudflare API that no production deployment exists, then use the existing Pages project with one reviewed manual Direct Upload;
- no deployment on pull request, push, rerun, or failure; do not retry an uncertain response, read deployment status instead.
- after the upload, check canonical deployment, HTML/WASM MIME, health, login and authorization. Keep production online and all further deployments on hold until the owner explicitly reauthorizes.

No credentials belong in this repository. No Worker, database, R2 or auth provider mutation is part of this Pages change.
