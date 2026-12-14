# Kandidat Neon Managed Better Auth

Pages dapat membangun panel Managed Auth pada frontend Leptos dengan dua nilai build publik. `AUREKA_NEON_AUTH_URL` harus berupa URL Auth branch yang diverifikasi, dengan path `/aureka_identity/auth` (atau `/neondb/auth` pada kandidat lama). `AUREKA_API_ORIGIN` harus dikonfigurasi ke origin HTTPS Pages yang sama untuk kandidat produksi. Browser meneruskan bukti sesi melalui jalur relatif `/api/v1/managed/session` dengan mode same-origin menuju binding Worker privat. Build tetap menambahkan origin yang dikonfigurasi ke CSP serta membundel SDK yang dikunci. Panel email hanya dimuat di tampilan masuk pada origin Pages AUREKA yang tepat, saat URL Neon diaktifkan saat build.

Worker menyediakan `GET /api/v1/managed/session` ketika `AUREKA_MANAGED_AUTH_ENABLED=1`. Worker menggunakan URL Auth yang sama melalui `AUREKA_NEON_AUTH_URL`. Gunakan binding `MANAGED_AUTH_HYPERDRIVE` dengan role khusus `aureka_managed_auth_runtime`, TLS, dan cache query nonaktif. Endpoint memeriksa tanda tangan Ed25519 dan klaim resmi, lalu membaca role dan unit primer dari database melalui tautan `(issuer, sub)`. Respons ini adalah konfirmasi identitas aplikasi. Route modul yang masih memakai sesi native belum menerima token Managed Auth.

## Urutan validasi

1. Verifikasi layanan Managed Auth pada database autentikasi yang telah diprovisioning. Verifikasi JWKS, issuer dan audience dari token provider yang benar-benar diterbitkan, bukan asumsi origin, trusted origin Pages, verifikasi email OTP, dan SMTP yang mendukung tautan reset.
2. Rehearse foundation `db/neon/managed_auth_identity_links_candidate.sql` kemudian kandidat kebijakan runtime `db/neon/managed_identity_links_candidate.sql` dengan role dan kebijakan native yang lengkap. Pemetaan memerlukan akun Neon terverifikasi dan ID pengguna internal yang diperiksa operator. Pendaftaran tidak memberikan role aplikasi. Role Managed Auth hanya dapat membaca empat tabel identitas melalui konteks issuer/subject yang ditetapkan oleh Worker setelah validasi JWT; role tidak memiliki hak baca hash kata sandi atau tulis identitas. Pencabutan tautan memblokir endpoint Managed Auth saat permintaan berikutnya.
3. Verifikasi login, pemulihan sesi, keluar, verifikasi email, dan reset dengan akun uji sintetis setelah layanan tersedia. Verifikasi seluruh jalur aplikasi yang menerima sesi, matriks izin efektif, unit scope, dan pencabutan akses. Terapkan pembatasan permintaan di edge sebelum membuka endpoint yang mengakses JWKS.
4. Untuk uji pemilik, gunakan identitas Neon terverifikasi yang sudah disetujui; periksa tujuan pemetaan terhadap profil admin AUREKA yang sah. Tautkan `(issuer, sub)` hasil token provider yang diverifikasi, jangan menggunakan persamaan alamat email sebagai dasar penetapan hak admin. Jangan menyalin kredensial atau membuat profil admin kedua. Pendaftaran publik tetap tertutup. Uji admin dan staf nonadmin secara terpisah, termasuk pemisahan akses unit. Pemeriksaan identitas saja tidak membuat workspace operasional.
5. Proses aktivasi menggunakan bukti rilis repositori. Flag Worker bernilai `0` pada kandidat.

## Google-only cutover candidate (owner direction, 2026-12-13)

The managed panel now uses Google social sign-in rather than password or OTP.
The GitHub Pages build must not generate or advertise dummy login pages.
The existing staff-origin restriction deliberately rejects shared github.io and
pages.dev hosts for native workspace sessions; do not relax that guard.
The existing managed panel's Pages callback and readback are historical,
not evidence of an operational staff login. Before production cutover, choose
the approved dedicated staff origin, align the SDK callback, trusted origins,
CSP and Worker service routes, and implement a verified session bridge with
revocation and effective unit/role checks. The current shared Google OAuth
credentials are for development only. Configure an organization-owned Google
OAuth client directly in Neon before production. Never commit its secret.
Existing authorized recovery routes remain unchanged until the replacement
passes real account login, logout, expiry, revocation and authorization checks.

## Canonical Pages entry correction

The exact canonical Pages hostname is now a production UI boundary even without an Auth build variable. The Google panel mounts only on that hostname when both the public Neon base URL and the same-origin API are configured. Native username/password transport remains restricted to its previously approved dedicated origin or isolated loopback. Do not interpret the successful managed identity readback as a native access session. The production gate remains in place pending the session exchange and module authorization.

## Google-only application-session exchange candidate

The canonical Pages host now mounts the managed Google form and denies unauthenticated private workspace navigation. POST /api/v1/managed/session verifies the signed Neon identity and exchanges it for an opaque access session bounded by the provider JWT expiry and five minutes. GET /api/v1/managed/active rechecks the application session and profile before frontend navigation; POST /api/v1/managed/logout revokes it. The candidate migration db/neon/managed_google_access_sessions_candidate.sql adds scoped write/read policies and a restricted link checker so disabled provider links deny access in known opaque-session consumers. The synthetic schema rehearsal covers cross-subject denial, expiry bounds, logout and disabled-link denial.

Release hold: run all CI at the final SHA, verify exact Pages browser behavior, rehearse and approve the migration against the real role/catalog configuration, verify the restricted Hyperdrive and edge rate limiter through the Pages service binding, deploy the reviewed Worker, and test real Google callback/claims and Super Admin identity mapping. Do not enable old password auth to make Google work; disable other Neon login methods only after the Google cutover and recovery review. The existing UI modules may remain synthetic/unconnected; the session bridge alone does not make every module operational. No production deployment or migration is implied by this commit.

## Password-first policy (owner direction, 2026-12-14)

Supersedes the historical Google-only and public-registration-closed directions above. Public registration is allowed; ordinary sign-in uses verified Neon email and password. No email OTP is requested on routine sign-in. Keep one-time ownership verification at registration and optional password recovery; never treat email verification, Neon directory role, or email equality as application approval. Google is a secondary option, not a dependency. Neon settings: email/password enabled, signup enabled, require verified email, send verification on signup, do not automatically send verification on signin, revoke sessions on password reset. The verified account must still be linked to an active application profile with an active role and valid room scope by an authorized Super Admin/operator. The Worker continues to reject unlinked, disabled, inactive, invalid-role or unverified identities; retain signature, expiry, rate limit, CORS, TLS, forced RLS and session readback protections.

### Approval workflow and release hold

The current account-management workspace is a reference view, not a production approval console. Existing administrator repository methods are candidates, not authorization to expose public routes. A Super Admin approval must be a server-side authenticated and audited transaction: review a verified Neon subject, choose an explicit application role and permitted room, resolve/create the internal account without a native password, establish the issuer/subject link, activate the approved profile, and revoke existing sessions on disable or privilege changes. Never auto-link by email or let registration choose its role. Until the admin console is wired and tested, an authorized operator must perform reviewed provisioning, without broadening the login runtime DB role; do not expose the owner DB connection, or provider management token, to the browser. Do not claim self-service approval, admin password reset or uninterrupted session renewal is production-ready merely because the login panel is present.

Acceptance: verified approved user signs in with password without OTP; verified unapproved user cannot access the dashboard; wrong password cannot initiate exchange; unverified user cannot obtain app access; role/room changes and deactivation revoke current access; admin UI actions reject non-admin, protect last admin, and produce audit events; recovery remains provider-side; verify real browser navigation, active session readback, and post-expiry restoration on GitHub Pages after merge. No Cloudflare Pages deployment required.

### Automatic session rotation candidate

Before the five-minute application session expires, the Rust listener asks the persistent Neon SDK to obtain a fresh verified JWT and exchange it through the same protected route. The replacement is verified by active-session readback, must match the currently active application identity, and revokes the previous opaque token after acceptance. Successful renewal retains the current workspace location. Explicit sign-out invalidates in-flight renewal and failure never extends the original session. No password or OTP is requested for ordinary renewal. Browser and server integration still require real-account acceptance; a revoked, expired or unavailable provider session must fail closed.
