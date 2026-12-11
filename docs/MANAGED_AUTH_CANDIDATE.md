# Kandidat Neon Managed Better Auth

Pages dapat membangun panel Managed Auth pada frontend Leptos dengan dua nilai build publik. `AUREKA_NEON_AUTH_URL` harus berupa URL Auth branch yang diverifikasi, dengan path `/aureka_identity/auth` (atau `/neondb/auth` pada kandidat lama). `AUREKA_API_ORIGIN` adalah origin HTTPS Worker aplikasi. Build menambahkan origin Neon dan Worker ke CSP serta membundel versi SDK yang dikunci. Panel hanya aktif pada origin Pages AUREKA.

Worker menyediakan `GET /api/v1/managed/session` ketika `AUREKA_MANAGED_AUTH_ENABLED=1`. Worker menggunakan URL Auth yang sama melalui `AUREKA_NEON_AUTH_URL`. Gunakan binding `MANAGED_AUTH_HYPERDRIVE` dengan role khusus `aureka_managed_auth_runtime`, TLS, dan cache query nonaktif. Endpoint memeriksa tanda tangan Ed25519 dan klaim resmi, lalu membaca role dan unit primer dari database melalui tautan `(issuer, sub)`. Respons ini adalah konfirmasi identitas aplikasi. Route modul yang masih memakai sesi native belum menerima token Managed Auth.

## Urutan validasi

1. Verifikasi layanan Managed Auth pada database autentikasi yang telah diprovisioning. Verifikasi JWKS, issuer dan audience dari token provider yang benar-benar diterbitkan, bukan asumsi origin, trusted origin Pages, verifikasi email OTP, dan SMTP yang mendukung tautan reset.
2. Rehearse foundation `db/neon/managed_auth_identity_links_candidate.sql` kemudian kandidat kebijakan runtime `db/neon/managed_identity_links_candidate.sql` dengan role dan kebijakan native yang lengkap. Pemetaan memerlukan akun Neon terverifikasi dan ID pengguna internal yang diperiksa operator. Pendaftaran tidak memberikan role aplikasi. Role Managed Auth hanya dapat membaca empat tabel identitas melalui konteks issuer/subject yang ditetapkan oleh Worker setelah validasi JWT; role tidak memiliki hak baca hash kata sandi atau tulis identitas. Pencabutan tautan memblokir endpoint Managed Auth saat permintaan berikutnya.
3. Verifikasi login, pemulihan sesi, keluar, verifikasi email, dan reset dengan akun uji sintetis setelah layanan tersedia. Verifikasi seluruh jalur aplikasi yang menerima sesi, matriks izin efektif, unit scope, dan pencabutan akses. Terapkan pembatasan permintaan di edge sebelum membuka endpoint yang mengakses JWKS.
4. Proses aktivasi menggunakan bukti rilis repositori. Flag Worker bernilai `0` pada kandidat.
