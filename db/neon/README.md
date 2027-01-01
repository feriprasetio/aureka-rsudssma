# Neon PostgreSQL Migrations (`db/neon/`)

Semua migrasi SQL di folder ini bersifat **100% aditif & idempoten** (`CREATE TABLE IF NOT EXISTS`, `CREATE OR REPLACE FUNCTION`, `CREATE INDEX IF NOT EXISTS`, `ON CONFLICT DO NOTHING`).

## Urutan Eksekusi Resmi

Eksekusi secara berurutan dari `0001` hingga `0018`. Untuk nomor migrasi ganda (`0008`, `0015`, `0016`), ikuti urutan eksplisit berikut:

1. `0001_quality_read_model.sql`
2. `0002_session_resolver.sql`
3. `0003_aureka_fullstack_alignment.sql`
4. `0004_aureka_connected_workspaces_rpc.sql`
5. `0005_superadmin_full_access_and_user_role_admin.sql`
6. `0006_aureka_platform_engines_rpc.sql`
7. `0007_aureka_enterprise_accreditation_security_rpc.sql`
8. **0008 (ganda)**:
   - `0008_aureka_session_never_expire.sql` (pertama)
   - `0008_staff_directory_2027_and_bulk_import.sql` (kedua)
9. `0009_monitoring_spo_sk_redesign.sql`
10. `0010_icd10_deterministic_engine_and_smf.sql`
11. `0011_pola_perawatan_los_readmisi_discharge.sql`
12. `0012_visite_oppe_and_biaya_riil_eklaim.sql`
13. `0013_pola_perawatan_full_analytics_rpc.sql`
14. `0014_indeks_pasien_360_and_komparasi_lintas_unit.sql`
15. **0015 (ganda)**:
   - `0015_profil_indikator_mutu_2026_fullstack.sql` (pertama)
   - `0015_wp1_full_sql_fixes.sql` (kedua)
16. **0016 (ganda)**:
   - `0016_medical_audit_redesign_v2.sql` (pertama)
   - `0016_spm_redesign_v2.sql` (kedua)
17. `0017_pola_perawatan_4tab_analytics_upgrade.sql`
18. `0018_sk_official_numbering.sql`

> Migrasi baru ke depan wajib menggunakan nomor urut unik mulai dari `0019_*`.

## Subfolder

- `archive-candidates/`: file `*_candidate.sql` dari fase rehearsal migrasi 2026 (arsip referensi).
- `ci/`: skrip dan fixture `ci_*` untuk pengujian terisolasi di CI.
