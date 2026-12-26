-- ============================================================================
-- AUREKA RSUD SSMA - Seed Indicator Profiles Tahun 2027 (38 Unit Lengkap)
-- Sumber: 34 Template Excel 2027 terverifikasi (183 indikator bebas bug)
--       + 4 Unit Retensi Skema 2026 (Room 5, 16, 17, 38)
-- Catatan: Idempoten via ON CONFLICT (profile_year, code, version) DO UPDATE.
-- ============================================================================
BEGIN;

-- Room 1 (Informasi dan Pengaduan) 1.1 [IND2027-R01-01]: Kecepatan Respon Terhadap Komplain
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 1, '1.1', 'Informasi dan Pengaduan', 'Kecepatan Respon Terhadap Komplain', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '>=', 75, '≥ 75%',
  'Jumlah Komplain yang Ditanggapi Dan Ditindaklanjuti Sesuai Waktu yang Ditetapkan Berdasarkan Grading', 'Jumlah Komplain yang Disurvei', 'event',
  '{"code_2027": "IND2027-R01-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Respon Tepat Waktu (Sesuai Grading Merah/Kuning/Hijau) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Respon Terlambat (Masalah Kompleks butuh investigasi Eksternal/Audit Medis mendalam) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Respon Terlambat (Pelapor sulit dihubungi/Tidak kooperatif saat validasi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Respon Terlambat (Kelalaian Petugas/Lupa tindak lanjut) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Respon Terlambat (Alur koordinasi internal lambat/Macet di unit terkait) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 1 (Informasi dan Pengaduan) 1.2 [IND2027-R01-02]: Pasien Tidak Mengerti Informasi yang Disampaikan Petugas
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 1, '1.2', 'Informasi dan Pengaduan', 'Pasien Tidak Mengerti Informasi yang Disampaikan Petugas', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '<=', 5, '≤ 5%',
  'Jumlah Pasien yang Tidak Mengerti dengan benar Penjelasan Petugas', 'Jumlah Pasien yang ingin Mendapatkan Informasi Pojok Informasi', 'event',
  '{"code_2027": "IND2027-R01-02", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Mengerti (Verifikasi pemahaman/Teach-back berhasil) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pasien Tidak Mengerti (Hambatan Bahasa/Dialek - Sedang diupayakan penerjemah) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pasien Tidak Mengerti (Hambatan Fisik/Kognitif - Demensia/Tuli/Penurunan Kesadaran) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Tidak Mengerti (Petugas menjelaskan terlalu cepat/Menggunakan istilah medis sulit) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Tidak Mengerti (Petugas tidak memverifikasi pemahaman pasien) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 2 (Informatika dan Teknologi) 2.1 [IND2027-R02-01]: Kecepatan Penyelesaian (Resolution Time) Segala Gangguan IT ≤ 1 Jam
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 2, '2.1', 'Informatika dan Teknologi', 'Kecepatan Penyelesaian (Resolution Time) Segala Gangguan IT ≤ 1 Jam', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '>=', 80, '≥ 80%',
  'Jumlah laporan IT yang berhasil ditangani dan diselesaikan (tuntas) dalam waktu <= 1 jam sejak keluhan diterima', 'Jumlah seluruh laporan IT yang teregistrasi/masuk ke unit IT', 'activity',
  '{"code_2027": "IND2027-R02-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Gangguan Selesai ≤ 1 Jam (Sistem/Perangkat normal kembali) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Penyelesaian > 1 Jam (Gangguan Pihak Ketiga: Provider Internet / Server BPJS / PLN Down) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Penyelesaian > 1 Jam (Menunggu Pengadaan / Pembelian Sparepart Hardware baru) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Penyelesaian > 1 Jam (Perbaikan Bug Mayor SIMRS yang membutuhkan eskalasi ke Vendor Utama) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Penyelesaian > 1 Jam (Tingkat kesulitan tinggi / Restore Database besar yang butuh waktu running sistem) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Penyelesaian > 1 Jam (Petugas IT terlambat merespon tiket / Lupa follow-up) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Penyelesaian > 1 Jam (Petugas IT tidak ada di tempat / Sedang istirahat tanpa ada yang standby) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Penyelesaian > 1 Jam (Salah diagnosa awal sehingga perbaikan tidak efektif dan berlarut-larut) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dapat Diselesaikan (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 3 (Instalasi Ambulance) 3.1 [IND2027-R03-01]: Keterlambatan Pelayanan Ambulance
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 3, '3.1', 'Instalasi Ambulance', 'Keterlambatan Pelayanan Ambulance', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 3, '≤ 3%',
  'Jumlah Keterlambatan Pelayanan Ambulance', 'Jumlah Permintaan Ambulance', 'event',
  '{"code_2027": "IND2027-R03-01", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pelayanan Tepat Waktu (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat (Stabilisasi Kondisi Pasien/Diselamatkan dulu) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat (Faktor Eksternal: Cuaca/Banjir/Macet Total) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat (Menunggu Keluarga Datang / Keluarga Mengurus Admin) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat (Supir Tidak Ada di Tempat / Sulit Dihubungi) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat (Masalah Teknis: Ambulans Mogok / Bensin Habis / Aki Soak) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat (RS Menahan Pasien karena Masalah Biaya / Uang Muka) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 4 (Instalasi Bedah Sentral) 4.1 [IND2027-R04-01]: Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 4, '4.1', 'Instalasi Bedah Sentral', 'Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R04-01", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP dan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 4 (Instalasi Bedah Sentral) 4.2 [IND2027-R04-02]: Kelengkapan Laporan Operasi <24 Jam
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 4, '4.2', 'Instalasi Bedah Sentral', 'Kelengkapan Laporan Operasi <24 Jam', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 95, '≥ 95%',
  'Jumlah Pasien dengan Laporan Operasi Lengkap <24 Jam', 'Jumlah Pasien yang Dilakukan Tindakan Operasi', 'patient_episode',
  '{"code_2027": "IND2027-R04-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Laporan Lengkap & Tuntas < 24 Jam (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Laporan > 24 Jam (Kendala Sistem E-RM/Jaringan Error - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Laporan > 24 Jam (Dokter Sakit/Incapacitated pasca operasi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Laporan > 24 Jam (Dokter Lupa/Menunda tanpa alasan valid) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Laporan Operasi (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 4 (Instalasi Bedah Sentral) 4.3 [IND2027-R04-03]: Penundaan Operasi Elektif
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 4, '4.3', 'Instalasi Bedah Sentral', 'Penundaan Operasi Elektif', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '<=', 5, '≤ 5%',
  'Jumlah Pasien yang Jadwal Operasinya Tertunda Lebih Dari 1 Jam', 'Jumlah Pasien Operasi Elektif', 'patient_episode',
  '{"code_2027": "IND2027-R04-03", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Operasi Sesuai Jadwal (Tepat Waktu) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Operasi Ditunda (Ada Operasi Cito/Emergency yang harus didahulukan di kamar yang sama) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Operasi Ditunda (Alasan Medis Pasien: Tensi Tinggi/Demam/Belum Puasa) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Operasi Ditunda (Dokter Operator/Anestesi Terlambat Datang) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Operasi Ditunda (Ketidaksiapan Alat/Ruangan/Masalah Administrasi RS) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 4 (Instalasi Bedah Sentral) 4.4 [IND2027-R04-04]: Tepat Lokasi, Prosedur, Pasien Operasi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 4, '4.4', 'Instalasi Bedah Sentral', 'Tepat Lokasi, Prosedur, Pasien Operasi', '(IMP-RS) Sasaran Keselamatan Pasien', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah tindakan operasi yang dilaksanakan dengan prosedur verifikasi keselamatan bedah fase Time Out secara lengkap (meliputi konfirmasi lisan identitas pasien, sisi operasi yang telah ditandai/site marking, jenis prosedur, dan dokumen penunjang) yang didokumentasikan dalam Surgical Safety Checklist sebelum insisi dimulai.', 'Jumlah seluruh tindakan operasi elektif maupun darurat (cito) yang dilaksanakan di Instalasi Bedah Sentral (IBS) pada periode tersebut.', 'patient_episode',
  '{"code_2027": "IND2027-R04-04", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tepat Lokasi, Prosedur, Pasien (Verifikasi Sign In, Time Out, Sign Out Lengkap) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Ada Penandaan Lokasi (Pengecualian Sesuai SPO: Organ Tunggal / Gigi / Mukosa / Bayi Prematur) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Prosedur Cito / Life Saving (Penandaan/Verifikasi dipersingkat demi nyawa - Sesuai SPO) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Salah Lokasi / Salah Prosedur / Salah Pasien (Kejadian Nyaris Cedera / Sentinel) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan Penandaan Lokasi (Padahal Indikasi Sisi Kanan/Kiri/Level) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan Time Out sebelum Insisi (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 4 (Instalasi Bedah Sentral) 4.5 [IND2027-R04-05]: Unplanned ICU Transfer
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 4, '4.5', 'Instalasi Bedah Sentral', 'Unplanned ICU Transfer', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 1, '≤ 1%',
  'Jumlah pasien operasi yang mengalami Unplanned ICU Transfer akibat kesalahan prosedur/monitoring', 'Jumlah pasien operasi dengan rencana awal post-op di Rawat Inap biasa', 'patient_episode',
  '{"code_2027": "IND2027-R04-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak Ada Transfer ICU Tidak Terencana (Pasien ke Ruang Rawat/ICU sesuai rencana awal) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Transfer ICU Tidak Terencana (Terjadi Komplikasi Medis Tak Terduga/Unavoidable - Misal: Syok Anafilaktik/Malignant Hyperthermia) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Transfer ICU Tidak Terencana (Perubahan kondisi pasien mendadak bukan akibat kesalahan prosedur) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Transfer ICU Tidak Terencana (Akibat Kesalahan Teknis Bedah/Anestesi/Monitoring Inadekuat) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 6 (Instalasi Gawat Darurat) 6.1 [IND2027-R06-01]: Angka Kematian di IGD ≤ 8 Jam Sejak Datang
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 6, '6.1', 'Instalasi Gawat Darurat', 'Angka Kematian di IGD ≤ 8 Jam Sejak Datang', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 2.5, '≤ 2.5%',
  'Jumlah Pasien Meninggal di IGD ≤ 8 Jam Sejak Datang', 'Jumlah Seluruh Pasien yang Ditangani di IGD', 'patient_episode',
  '{"code_2027": "IND2027-R06-01", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Hidup (Dirawat/Pulang/Rujuk) atau Meninggal > 8 jam (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Meninggal ≤ 8 jam (DOA - Dead on Arrival / Datang Nadi Tak Teraba) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Meninggal ≤ 8 jam (Cedera Inkompatibel dengan Kehidupan / Pasien Terminal / DNR) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Meninggal ≤ 8 jam (Diduga akibat keterlambatan penanganan/Triage tidak tepat) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 6 (Instalasi Gawat Darurat) 6.2 [IND2027-R06-02]: Door-to-Decision Time
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 6, '6.2', 'Instalasi Gawat Darurat', 'Door-to-Decision Time', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien dengan Keputusan Medis Definitif Kurang Dari 2 Jam', 'Jumlah Pasien IGD yang Diobservasi', 'patient_episode',
  '{"code_2027": "IND2027-R06-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Keputusan Medis ≤  4 Jam (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Keputusan > 4 Jam (Menunggu hasil Penunjang Cito/Observasi Ketat/Konsul Sulit) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Keputusan > 4 Jam (Menunggu keluarga untuk persetujuan tindakan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Keputusan > 4 Jam (Dokter terlambat memeriksa/Menumpuk tanpa alasan medis) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 6 (Instalasi Gawat Darurat) 6.3 [IND2027-R06-03]: DPJP On-Call Response Time
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 6, '6.3', 'Instalasi Gawat Darurat', 'DPJP On-Call Response Time', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 90, '≥ 90%',
  'Jumlah Pasien dengan DPJP On-Call Response Time ≤30 Menit', 'Jumlah Pasien yang Dikonsulkan ke DPJP', 'patient_episode',
  '{"code_2027": "IND2027-R06-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Respon DPJP Tepat Waktu (Sesuai SPO) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Respon Terlambat (DPJP sedang Operasi Cito/Tindakan di tempat lain - Ada Backup) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Respon Terlambat (Gangguan Sinyal/Teknis Komunikasi - Terverifikasi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Respon Terlambat / Tidak Ada Respon (Tanpa alasan jelas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 6 (Instalasi Gawat Darurat) 6.4 [IND2027-R06-04]: Kejadian Antrian Pasien Rawat Inap
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 6, '6.4', 'Instalasi Gawat Darurat', 'Kejadian Antrian Pasien Rawat Inap', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah Pasien Transfer Rawat Inap yang Tertahan di IGD Lebih Dari 2 Jam', 'Jumlah Pasien Transfer Rawat Inap Dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R06-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Pindah ke Ruangan ≤ 2 Jam (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Kapasitas Bed Rawat Inap Penuh/BOR 100% (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Menunggu Kamar Isolasi Khusus/ICU Penuh (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Masalah Kesiapan Kamar/Cleaning Service Lambat/Admin (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 6 (Instalasi Gawat Darurat) 6.5 [IND2027-R06-05]: Kelengkapan Data Asesmen Awal Keperawatan
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 6, '6.5', 'Instalasi Gawat Darurat', 'Kelengkapan Data Asesmen Awal Keperawatan', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah Pasien dengan TTV, Alergi, Risiko Jatuh, Skrining Nyeri yang terisi lengkap', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R06-05", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Lengkap (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital Tidak Terisi (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tingkat Kesadaran Tidak Terisi (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Terisi (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Terisi (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Terisi (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Ada Data Terisi Karena D.O.A/APS (Code 2)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 6 (Instalasi Gawat Darurat) 6.6 [IND2027-R06-06]: Ketidaksediaan Bed Karena Overcrowding
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 6, '6.6', 'Instalasi Gawat Darurat', 'Ketidaksediaan Bed Karena Overcrowding', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah Pasien IGD tidak dirawat di Bed', 'Jumlah Pasien IGD yang masuk saat observasi', 'patient_episode',
  '{"code_2027": "IND2027-R06-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dapat Bed / IGD Tidak Padat / Terkendali (Aman) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pasien Tidak Dapat Bed (Overcrowded Akibat Bencana Massal/Wabah/Lonjakan Pasien Tiba-tiba) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Tidak Dapat Bed (Overcrowded Akibat Access Block / Pasien Boarding menumpuk tidak terurai) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Tidak Dapat Bed (Overcrowded Kekurangan SDM Jaga dibanding jumlah pasien) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 6 (Instalasi Gawat Darurat) 6.7 [IND2027-R06-07]: Waktu Tanggap Pelayanan Dokter di Gawat Darurat
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 6, '6.7', 'Instalasi Gawat Darurat', 'Waktu Tanggap Pelayanan Dokter di Gawat Darurat', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien gawat darurat yang mendapatkan pelayanan medis dari dokter dalam waktu ≤ 5 menit sejak tiba di IGD', 'Jumlah seluruh pasien gawat darurat yang datang ke IGD dan dijadikan sampel observasi pada periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R06-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Triase Merah / Resusitasi (Waktu Tanggap 0-5 Menit) - Sesuai Target (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Triase Kuning / Urgen (Waktu Tanggap < 30 Menit) - Sesuai Target (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Triase Hijau / Tidak Gawat (Waktu Tanggap < 60 Menit) - Sesuai Target (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat dari Target Triase (Kondisi Overcrowded / Bencana Massal / Korban Massal di IGD) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat dari Target Triase (Dokter Jaga sedang melakukan Resusitasi/Life Saving pada pasien lain) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat dari Target Triase (Dokter Tidak Berada di Tempat / Sedang Istirahat tanpa Handover) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat dari Target Triase (Kelalaian Petugas Triase / Perawat terlambat melapor ke dokter) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat dari Target Triase (Pelayanan medis tertunda karena proses Administrasi/Pendaftaran Loket) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 7 (Instalasi Gizi) 7.1 [IND2027-R07-01]: Kepatuhan Pelaksanaan Asesmen PAGT pada Pasien Berisiko Malnutrisi Pada Hari Pertama Rawat
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 7, '7.1', 'Instalasi Gizi', 'Kepatuhan Pelaksanaan Asesmen PAGT pada Pasien Berisiko Malnutrisi Pada Hari Pertama Rawat', '(IMP-Unit) Audit OPPE', 'IMP-Unit',
  '%', '=', 90, '90%',
  'Jumlah rekam medis pasien dengan hasil skrining keperawatan "Berisiko Malnutrisi" yang telah dilakukan asesmen gizi lanjutan (PAGT) oleh Dietisien dan didokumentasikan di rekam medis', 'Jumlah seluruh rekam medis pasien rawat inap dengan hasil skrining awal "Berisiko Malnutrisi" pada periode audit tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R07-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Asesmen PAGT Dilakukan & Terdokumentasi < 24 Jam (Sesuai Target) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan Asesmen (Pasien Pulang APS / Dirujuk / Meninggal < 24 Jam) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan Asesmen (Pasien/Keluarga Menolak Visitasi/Asesmen Gizi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan Asesmen (Kondisi Medis Kritis / Tindakan Cito Terus-menerus di hari pertama) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Asesmen Terlambat > 24 Jam (Dietisien Lupa Visit / Beban Kerja Overload) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan Asesmen Sama Sekali (Kelalaian Dietisien) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan Asesmen (Perawat Ruangan Lupa/Terlambat Melaporkan Hasil Skrining Awal) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Asesmen Dilakukan tapi Tidak Didokumentasikan di Rekam Medis / CPPT (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 8 (Instalasi Hemodialisis) 8.1 [IND2027-R08-01]: Angka Kejadian Kegagalan Kanulasi Akses Vaskular (AV Shunt/Cimino)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 8, '8.1', 'Instalasi Hemodialisis', 'Angka Kejadian Kegagalan Kanulasi Akses Vaskular (AV Shunt/Cimino)', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 5, '≤ 5%',
  'Jumlah prosedur kanulasi AV Shunt yang memerlukan lebih dari 1 kali tusukan jarum pada satu titik akses, atau terjadi hematoma/infiltrasi saat insersi.', 'Jumlah total prosedur kanulasi AV Shunt yang dilakukan oleh perawat tersebut.', 'patient_episode',
  '{"code_2027": "IND2027-R08-01", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Kanulasi Berhasil (1x Tusuk, Lancar, QB Adekuat) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 1, "label": "Kanulasi Berhasil (2x Tusuk - Masih dalam toleransi SPO) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Gagal / Sulit (Akses Vaskular Bermasalah: Stenosis / Aneurisma / Belum Matur) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Gagal (Faktor Pasien: Gelisah / Tremor / Menarik Tangan saat ditusuk) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Gagal dengan Komplikasi (Hematoma / Infiltrasi / Bengkak Besar) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Gagal (Melanggar SPO: Mencoba > 2-3x tanpa minta bantuan Senior/Dokter) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Gagal (Salah Lokasi / Menusuk di area Infeksi atau Aneurisma Tipis) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 8 (Instalasi Hemodialisis) 8.2 [IND2027-R08-02]: Capaian Adekuasi Dialisis (Kt/V) Pada Pasien Rutin
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 8, '8.2', 'Instalasi Hemodialisis', 'Capaian Adekuasi Dialisis (Kt/V) Pada Pasien Rutin', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien hemodialisis rutin yang hasil Kt/V-nya mencapai target (≥ 1.8 atau sesuai standar RS', 'Jumlah seluruh pasien hemodialisis rutin yang diperiksa Kt/V pada periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R08-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Target Tercapai (Kt/V ≥ 1.2 atau ≥ 1.8 untuk HD 2x/minggu) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Masalah Akses Vaskular/CDL Macet/Flow tidak optimal karena pembuluh darah) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Durasi HD terpotong karena pasien Kram/Hipotensi/Minta Stop) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Target Tidak Tercapai (Resep HD tidak adekuat/QB dikecilkan tanpa indikasi medis) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Target Tidak Tercapai (Kesalahan setting mesin/Human Error) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 8 (Instalasi Hemodialisis) 8.3 [IND2027-R08-03]: Hipotensi Intradialisis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 8, '8.3', 'Instalasi Hemodialisis', 'Hipotensi Intradialisis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 20, '≤ 20%',
  'Jumlah sesi hemodialisis dimana terjadi hipotensi (Penurunan Sistolik ≥ 20 mmHg atau muncul gejala klinis kram/pusing/mual)', 'Jumlah seluruh sesi (tindakan) hemodialisis pada periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R08-03", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak Terjadi Hipotensi Intradialisis (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terjadi Hipotensi (Pasien dengan Kardiomiopati/Gagal Jantung Berat/Sepsis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terjadi Hipotensi (Pasien tidak patuh pembatasan cairan/Interdialytic Weight Gain > 5%) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terjadi Hipotensi (Penarikan cairan/UFR terlalu agresif melebihi toleransi tanpa monitoring ketat) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Terjadi Hipotensi (Salah penetapan Berat Badan Kering/Dry Weight) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 8 (Instalasi Hemodialisis) 8.4 [IND2027-R08-04]: Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 8, '8.4', 'Instalasi Hemodialisis', 'Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R08-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP dan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 9 (Instalasi Laboratorium) 9.1 [IND2027-R09-01]: Angka Kejadian Penerimaan Sampel Tanpa Order Medis (Unordered Specimen)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 9, '9.1', 'Instalasi Laboratorium', 'Angka Kejadian Penerimaan Sampel Tanpa Order Medis (Unordered Specimen)', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah spesimen fisik yang diterima di loket laboratorium tanpa disertai permintaan pemeriksaan yang sah dan terverifikasi (baik melalui input SIMRS/RME maupun formulir permintaan manual) pada saat waktu kedatangan spesimen', 'Jumlah seluruh spesimen fisik yang diterima oleh instalasi laboratorium pada periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R09-01", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Sampel Diterima dengan Order Valid (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tanpa Order di Awal (Kasus Code Blue / Resusitasi Cito / IGD Darurat - Order menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tanpa Order di Awal (SIMRS/Jaringan Down - Sampel dikirim darurat sebelum form manual siap) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanpa Order (Kelalaian Petugas Ruangan / Lupa Menginput di SIMRS sebelum sampel dikirim) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanpa Order (Hanya berdasarkan instruksi lisan dokter tanpa bukti tertulis/input sistem) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanpa Order (Miskomunikasi Ruangan: Sampel dikirim padahal rencana lab sudah dibatalkan DPJP) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 9 (Instalasi Laboratorium) 9.2 [IND2027-R09-02]: Keterlambatan Pengambilan Sampel di IGD oleh Plebotomi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 9, '9.2', 'Instalasi Laboratorium', 'Keterlambatan Pengambilan Sampel di IGD oleh Plebotomi', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 10, '≤ 10%',
  'Jumlah pasien IGD yang diambil sampelnya ≥30 Menit diorder IGD', 'Jumlah pasien IGD yang diorder pemeriksaan lab', 'patient_episode',
  '{"code_2027": "IND2027-R09-02", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pengambilan Sampel Tepat Waktu (Sesuai Standar) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat (Kesulitan Akses Vena/Hard Stick/Vena Kolaps - Butuh waktu lama) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat (Pasien Agitatif/Perlu restrain/Situasi Crowded Bencana Massal) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat (Petugas kurang responsif/Menumpuk order tanpa alasan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat (Lupa membawa peralatan/Salah tabung sehingga harus bolak-balik) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": null, "label": "Bukan Sampling Plebotomi", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 9 (Instalasi Laboratorium) 9.3 [IND2027-R09-03]: Waktu Lapor Hasil Tes Kritis Laboratorium
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 9, '9.3', 'Instalasi Laboratorium', 'Waktu Lapor Hasil Tes Kritis Laboratorium', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '=', 100, '100%',
  'Jumlah Pemeriksaan Laboratorium Kritis yang Dilaporkan < 30 Menit', 'Jumlah Pemeriksaan Laboratorium Kritis', 'patient_episode',
  '{"code_2027": "IND2027-R09-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Lapor < 30 Menit & Terdokumentasi (TBaK) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Lapor > 30 Menit (Dokter/Ruangan Sulit Dihubungi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Lapor > 30 Menit (Gangguan Sistem Komunikasi/Telpon RS Rusak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Lapor > 30 Menit (Petugas lupa lapor/Tidak menyadari ada nilai kritis) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lapor Nilai Kritis (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Bukan Lab Kritis", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 9 (Instalasi Laboratorium) 9.4 [IND2027-R09-04]: Darah yang terbuang setelah crossmatch
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 9, '9.4', 'Instalasi Laboratorium', 'Darah yang terbuang setelah crossmatch', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 1, '≤ 1%',
  'Jumlah kantong darah yang dibatalkan setelah proses crossmatch', 'Jumlah kantong darah yang diorder', 'patient_episode',
  '{"code_2027": "IND2027-R09-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Darah Terpakai (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 1, "label": "Darah Dikembalikan ke Stok dalam kondisi baik (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Darah Terbuang (Pasien Meninggal Dunia sebelum transfusi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Darah Terbuang (Batal Transfusi karena perbaikan klinis mendadak/Kontraindikasi medis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Darah Terbuang (Darah Expired karena lupa dikembalikan/Disimpan di suhu ruang terlalu lama di ruangan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Darah Terbuang (Salah identitas pasien/Salah golongan darah saat permintaan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Hasil Terlambat (Masalah administrasi/Sampel terselip) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 9 (Instalasi Laboratorium) 9.5 [IND2027-R09-05]: Waktu Tunggu Hasil Pemeriksaan Jaringan Histopatologi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 9, '9.5', 'Instalasi Laboratorium', 'Waktu Tunggu Hasil Pemeriksaan Jaringan Histopatologi', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien dengan pemeriksaan histopatologi yang hasilnya keluar ≤7 Hari Kerja', 'Jumlah pasien dengan pemeriksaan histopatologi', 'patient_episode',
  '{"code_2027": "IND2027-R09-05", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Hasil Selesai Tepat Waktu (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Hasil Terlambat (Jaringan Keras/Tulang butuh Dekalsifikasi lama) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Hasil Terlambat (Perlu Pemrosesan Tambahan/Pewarnaan Khusus/Imunohistokimia) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Hasil Terlambat (Irisan jaringan tidak layak/Perlu potong ulang blok parafin) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Hasil Terlambat (Antrian pembacaan menumpuk/Dokter PA Cuti tanpa pengganti) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 10 (Instalasi Radiologi) 10.1 [IND2027-R10-01]: Keterlambatan Hasil Rontgen
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 10, '10.1', 'Instalasi Radiologi', 'Keterlambatan Hasil Rontgen', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 5, '≤ 5%',
  'Jumlah Rontgen yang terlambat', 'Jumlah permintaan Radiologi', 'patient_episode',
  '{"code_2027": "IND2027-R10-01", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Hasil Tepat Waktu (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Hasil Terlambat (Gangguan PACS/Jaringan IT/Komputer Error) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Hasil Terlambat (Kasus Sulit butuh Konsul/Banding / Dokter sedang tindakan USG Cito) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Hasil Terlambat (Dokter Tidak Ada di Tempat tanpa Pendelegasian) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Hasil Terlambat (Keterlambatan Admin mengetik hasil bacaan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Hasil Terlambat (Pelayanan Ditunda Oleh Radiografer Tanpa Alasan Medis) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 10 (Instalasi Radiologi) 10.2 [IND2027-R10-02]: Pengulangan Radiologi Pemeriksaan Rontgen
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 10, '10.2', 'Instalasi Radiologi', 'Pengulangan Radiologi Pemeriksaan Rontgen', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 2, '≤ 2%',
  'Jumlah Pasien dengan Pengulangan Rontgen', 'Jumlah Pasien Radiologi yang Dilayani', 'patient_episode',
  '{"code_2027": "IND2027-R10-02", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Foto Jadi Baik (Satu kali eksposi) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Foto Diulang (Faktor Pasien: Bergerak tidak terkontrol/Anak-anak/Trauma Berat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Foto Diulang (Faktor Alat: Tube Error/Grid Artifact mendadak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Foto Diulang (Kesalahan Posisi/Positioning / Terpotong) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Foto Diulang (Faktor Eksposi Salah: Terlalu Terang/Gelap - Human Error) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Foto Diulang (Ada benda logam/kalung/kancing yang lupa dilepas petugas) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 10 (Instalasi Radiologi) 10.3 [IND2027-R10-03]: Kerusakan Film Radiologi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 10, '10.3', 'Instalasi Radiologi', 'Kerusakan Film Radiologi', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 1, '≤ 1%',
  'Jumlah Pasien dengan Kerusakan Film Radiologi', 'Jumlah Pasien Radiologi yang Dilayani', 'patient_episode',
  '{"code_2027": "IND2027-R10-03", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Film Baik / Tidak Ada Kerusakan (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Film Rusak (Akibat Hardware Failure) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Film Rusak (Kesalahan Operator/Human Error saat printing / Salah Layout) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Film Rusak (Terkena Cahaya/Basah/Kelalaian Penyimpanan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 10 (Instalasi Radiologi) 10.4 [IND2027-R10-04]: Kekosongan BHP dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 10, '10.4', 'Instalasi Radiologi', 'Kekosongan BHP dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien Radiologi yang Dilayani', 'patient_episode',
  '{"code_2027": "IND2027-R10-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 11 (Instalasi Rawat Jalan) 11.1 [IND2027-R11-01]: Waktu Tunggu Rawat Jalan
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 11, '11.1', 'Instalasi Rawat Jalan', 'Waktu Tunggu Rawat Jalan', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '=', 100, '100%',
  'Jumlah Pasien Dengan Waktu Tunggu < 60 Menit', 'Jumlah Pasien yang Diobservasi', 'provider_day',
  '{"code_2027": "IND2027-R11-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "minutes"}'::jsonb, '[]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 12 (Instalasi Rehab Medik) 12.1 [IND2027-R12-01]: Efektivitas Tindakan Rehab Medik
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 12, '12.1', 'Instalasi Rehab Medik', 'Efektivitas Tindakan Rehab Medik', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 80, '80%',
  'Jumlah pasien yang menyelesaikan satu siklus program terapi dan mencapai target perbaikan fungsional yang ditetapkan (misalnya: peningkatan skor Barthel Index, penurunan skor nyeri VAS, atau peningkatan lingkup gerak sendi/ROM) pada saat evaluasi akhir.', 'umlah seluruh pasien yang telah menyelesaikan satu siklus program rehabilitasi medik (telah dilakukan evaluasi akhir/discharge) pada periode tersebut.', 'patient_episode',
  '{"code_2027": "IND2027-R12-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Target Tercapai (Ada Perbaikan Fungsional / Nyeri Berkurang) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Penyakit Progresif / Degeneratif Berat / Usia Lanjut) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Pasien Tidak Patuh Program Latihan di Rumah) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Target Tidak Tercapai (Program Terapi Tidak Adekuat / Dosis Kurang) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Target Tidak Tercapai (Kesalahan Evaluasi Awal) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 12 (Instalasi Rehab Medik) 12.2 [IND2027-R12-02]: Kejadian Drop Out dari Program Rehab Medik Tanpa Izin Dokter
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 12, '12.2', 'Instalasi Rehab Medik', 'Kejadian Drop Out dari Program Rehab Medik Tanpa Izin Dokter', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 50, '50%',
  'Jumlah pasien yang menghentikan kunjungan terapi selama ≥ 3 kali berturut-turut (atau sesuai kebijakan RS) tanpa adanya instruksi penghentian (discharge) atau persetujuan medis dari DPJP (Dokter Sp.K.F.R).', 'Jumlah seluruh pasien yang terdaftar aktif dalam program paket rehabilitasi medik pada periode berjalan.', 'patient_episode',
  '{"code_2027": "IND2027-R12-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Patuh / Selesai Program (Discharge Resmi) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Drop Out (Pasien Meninggal Dunia / Pindah Domisili) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Drop Out (Sakit Berat / Dirawat Inap / Kontraindikasi Latihan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Drop Out (Masalah Biaya / Transportasi - Faktor Sosial) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Drop Out (Pasien Bosan / Kurang Motivasi / Tidak Diedukasi Ulang) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Drop Out (Kecewa dengan Pelayanan / Antrian Lama) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 12 (Instalasi Rehab Medik) 12.3 [IND2027-R12-03]: Kejadian Jatuh Saat Program Rehab Medik
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 12, '12.3', 'Instalasi Rehab Medik', 'Kejadian Jatuh Saat Program Rehab Medik', '(IMP-RS) Sasaran Keselamatan Pasien', 'IMP-RS',
  '%', '=', 1, '1%',
  'Jumlah kejadian pasien jatuh (fall incidence) yang terjadi selama proses terapi berlangsung di area gimnasium, hidroterapi, atau ruang modalitas rehabilitasi medik.', 'Jumlah total kunjungan pasien (patient visits) di Instalasi Rehabilitasi Medik pada periode tersebut.', 'patient_episode',
  '{"code_2027": "IND2027-R12-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak Ada Kejadian Jatuh (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Jatuh (Kondisi Medis Mendadak: Kejang/Pingsan/Serangan Jantung) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Jatuh (Pasien Tidak Kooperatif / Melanggar Instruksi Terapis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Jatuh (Alat Rusak / Kursi Roda Rem Blong / Lantai Licin) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Jatuh (Kelalaian Pengawasan Petugas saat Latihan) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 12 (Instalasi Rehab Medik) 12.4 [IND2027-R12-04]: Kejadian Salah Tindakan Rehab Medik
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 12, '12.4', 'Instalasi Rehab Medik', 'Kejadian Salah Tindakan Rehab Medik', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah insiden kesalahan prosedur terapi, meliputi: salah pasien (wrong patient), salah sisi (wrong site), salah modalitas (wrong modality), atau salah dosis/intensitas (misal: burn injury akibat dosis diathermy berlebih).', 'Jumlah seluruh tindakan/prosedur terapi yang dilakukan oleh fisioterapis, terapis wicara, atau okupasi terapis pada periode tersebut.', 'patient_episode',
  '{"code_2027": "IND2027-R12-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tindakan Tepat (Benar Pasien, Sisi, Dosis, Cara) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Salah Tindakan (Salah Identifikasi Pasien / Wrong Patient) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Salah Tindakan (Salah Sisi Tubuh / Wrong Site) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Salah Tindakan (Salah Modalitas Alat) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Salah Tindakan (Overdosis / Luka Bakar Diathermy / Cedera Alat) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 12 (Instalasi Rehab Medik) 12.5 [IND2027-R12-05]: Kepatuhan Batas Durasi Pelayanan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 12, '12.5', 'Instalasi Rehab Medik', 'Kepatuhan Batas Durasi Pelayanan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 90, '90%',
  'Jumlah pasien yang mendapatkan pelayanan rehabilitasi medik (mulai dari registrasi ulang hingga selesai tindakan) dalam rentang waktu sesuai standar yang ditetapkan RS', 'Jumlah sampel pasien rehabilitasi medik yang diamati waktu pelayanannya pada periode tersebut.', 'patient_episode',
  '{"code_2027": "IND2027-R12-05", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Waktu Pelayanan Sesuai Standar (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat (Masalah Sistem RS / Jaringan Error / Antrian Admin) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat (Pasien Datang Terlambat dari Jadwal) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terlambat (Kondisi Pasien Butuh Istirahat / Jeda di tengah terapi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat (Petugas Datang Terlambat / Memulai Sesi Molor) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terlambat (Kekurangan Alat / Manajemen Jadwal Buruk) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 12 (Instalasi Rehab Medik) 12.6 [IND2027-R12-06]: Tidak Tersedianya Media Terapi Rehab Medik (Media Edukasi, Matras, Alat Latihan)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 12, '12.6', 'Instalasi Rehab Medik', 'Tidak Tersedianya Media Terapi Rehab Medik (Media Edukasi, Matras, Alat Latihan)', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah sesi terapi yang mengalami penundaan, pembatalan, atau modifikasi tindakan sub-optimal akibat ketidaktersediaan atau kerusakan fungsi alat medis (diathermy, ultrasound, traksi), alat latihan (matras, dumbbell), atau media edukasi saat dibutuhkan.', 'Jumlah seluruh sesi terapi rehabilitasi medik yang dijadwalkan atau diresepkan oleh Dokter Spesialis Kedokteran Fisik dan Rehabilitasi (Sp.K.F.R) pada periode tersebut.', 'patient_episode',
  '{"code_2027": "IND2027-R12-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Media Tersedia / Terapi Berjalan Sesuai Rencana (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Media Tidak Tersedia (Petugas Membawa Sendiri) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 13 (Instalasi Rekam Medis) 13.1 [IND2027-R13-01]: Kegagalan Pengajuan Klaim
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 13, '13.1', 'Instalasi Rekam Medis', 'Kegagalan Pengajuan Klaim', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '<=', 1, '≤ 1%',
  'Jumlah Rekam Medis yang Ditolak/Diminta Perbaikan oleh BPJS Kesehatan', 'Jumlah Rekam Medis yang Diajukan ke BPJS Kesehatan', 'patient_episode',
  '{"code_2027": "IND2027-R13-01", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Klaim Layak / Lolos Verifikasi (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Klaim Pending/Dispute (Perbedaan persepsi koding klinis - RS memiliki dasar medis kuat untuk sanggah) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Klaim Gagal (Akibat kepesertaan pasien bermasalah/Non-Aktif dari pusat, bukan kesalahan RS) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Klaim Gagal/Tolak (Coding Error / Salah Kode Diagnosa & Tindakan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Klaim Gagal/Tolak (Kelengkapan berkas penunjang kurang/Hasil penunjang tidak dilampirkan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Klaim Gagal/Tolak (Terlambat pengajuan melewati batas waktu klaim) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 13 (Instalasi Rekam Medis) 13.2 [IND2027-R13-02]: Ketidaklengkapan Pengisian Catatan Medis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 13, '13.2', 'Instalasi Rekam Medis', 'Ketidaklengkapan Pengisian Catatan Medis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 1, '≤ 1%',
  'Jumlah Catatan Rekam Medis yang Belum Lengkap Dan Benar Dalam 14 Hari', 'Jumlah Catatan Rekam Medis', 'patient_episode',
  '{"code_2027": "IND2027-R13-02", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Lengkap (Terisi lengkap ≤ 24 jam setelah pasien pulang) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Kendala Sistem E-RM Error/Server Down - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Dokter Penanggung Jawab Sakit/Cuti Darurat/Meninggal) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Resume Medis belum diisi/Diagnosa Utama kosong) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Tidak ada Tanda Tangan/Nama Terang DPJP) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Laporan Operasi/Anestesi tidak ada) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.1 [IND2027-R14-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.1', 'Intensive Care Unit & High Care Unit', 'Kepatuhan Jam Visite Dokter Spesialis', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R14-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.2 [IND2027-R14-02]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.2', 'Intensive Care Unit & High Care Unit', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R14-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tingkat Kesadaran Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Status Nutrisi/Diet Salah Input (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.3 [IND2027-R14-03]: Kepatuhan Identifikasi Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.3', 'Intensive Care Unit & High Care Unit', 'Kepatuhan Identifikasi Pasien', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '=', 100, '100%',
  'Jumlah Pemberi Pelayanan yang Melakukan Identifikasi Pasien Secara Benar Dalam Periode Observasi', 'Jumlah Pemberi Pelayanan yang Diobservasi Dalam Periode Observasi', 'patient_episode',
  '{"code_2027": "IND2027-R14-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Identifikasi Dilakukan Sesuai SPO (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Identifikasi Khusus (Pasien \"Mr. X\" tanpa identitas saat masuk - Gelang sementara) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Gelang Dilepas Sementara (Untuk akses arteri/luka bakar luas - Segera dipasang kembali) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan Identifikasi sebelum tindakan (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Gelang Identitas Tidak Terpasang (Tanpa alasan jelas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.4 [IND2027-R14-04]: Kepatuhan Penggunaan Alat Pelindung Diri
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.4', 'Intensive Care Unit & High Care Unit', 'Kepatuhan Penggunaan Alat Pelindung Diri', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '=', 100, '100%',
  'Jumlah Petugas yang Patuh Menggunakan APD Sesuai Indikasi Dalam Periode Observasi', 'Jumlah Seluruh Petugas yang Terindikasi Menggunakan APD Dalam Periode Observasi', 'patient_episode',
  '{"code_2027": "IND2027-R14-04", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "APD Lengkap & Sesuai Indikasi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "APD Tidak Lengkap (Stok APD Kosong/Habis dari Farmasi/Logistik) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "APD Tidak Lengkap (Situasi Life Saving mendadak, misal: menahan perdarahan masif segera) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Pakai APD padahal tersedia (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pemakaian APD Salah (Masker di dagu / Sarung tangan tidak ganti antar pasien) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.5 [IND2027-R14-05]: Kepatuhan Upaya Pencegahan Risiko Cedera Akibat Pasien Jatuh
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.5', 'Intensive Care Unit & High Care Unit', 'Kepatuhan Upaya Pencegahan Risiko Cedera Akibat Pasien Jatuh', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien Rawat Inap Berisiko Tinggi Jatuh yang Mendapatkan Ketiga Upaya Pencegahan Risiko Jatuh', 'Jumlah Pasien Rawat Inap Berisiko Tinggi Jatuh yang Diobservasi', 'patient_episode',
  '{"code_2027": "IND2027-R14-05", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Upaya Pencegahan Dilakukan (Bedrail Naik/Roda Terkunci/Assesment Ulang) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan Restrain (Keluarga Menolak Restrain padahal gelisah - Ada TTD Penolakan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terjadi Jatuh/Cedera (Bedrail Turun/Lupa dikunci) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan Assesment Risiko Jatuh (Morse/Humpty Dumpty) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.6 [IND2027-R14-06]: Komunikasi Interpersonal Dalam Perawatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.6', 'Intensive Care Unit & High Care Unit', 'Komunikasi Interpersonal Dalam Perawatan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '<=', 5, '≤ 5%',
  'Jumlah Pasien yang dirawat dengan kendala komunikasi antar tenaga kesehatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R14-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Komunikasi Efektif (Metode SBAR / Edukasi Keluarga Terlaksana & Paham) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Komunikasi Tertunda (Situasi Code Blue / Resusitasi Prioritas) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Komunikasi Terhambat (Kendala Bahasa/Budaya - Sedang diupayakan penerjemah) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Komunikasi/Operan Jaga Tidak Lengkap (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Komunikasi Buruk (Etika kurang/Ketusal/Marah pada pasien atau keluarga) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.7 [IND2027-R14-07]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.7', 'Intensive Care Unit & High Care Unit', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R14-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.8 [IND2027-R14-08]: Waktu Perawatan yang Panjang di ICU
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.8', 'Intensive Care Unit & High Care Unit', 'Waktu Perawatan yang Panjang di ICU', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah Pasien Selesai Perawatan Dari ICU yang Lebih Dari 14 Hari', 'Jumlah Pasien Pulang Pada Hari Tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R14-08", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Waktu Rawat Sesuai Target Klinis (Pindah/Pulang saat stabil) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Waktu Rawat Panjang (Kondisi Medis Berat/Sepsis/Gagal Sapih Ventilator - Justifikasi Medis Kuat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Waktu Rawat Panjang (Menunggu Kamar Rawat Inap/HCU Penuh - Exit Block) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Waktu Rawat Panjang (Menunggu Persetujuan Keluarga/Masalah Biaya/Sosial) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Waktu Rawat Panjang (Dokter jarang visite/Rencana pindah tertunda tanpa alasan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 14 (Intensive Care Unit & High Care Unit) 14.9 [IND2027-R14-09]: Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 14, '14.9', 'Intensive Care Unit & High Care Unit', 'Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R14-09", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP dan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 15 (Komite Medik) 15.1 [IND2027-R15-01]: Capaian Kehadiran Pertemuan Ilmiah Rutin di Komite Medik
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 15, '15.1', 'Komite Medik', 'Capaian Kehadiran Pertemuan Ilmiah Rutin di Komite Medik', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '>=', 50, '≥ 50%',
  'Jumlah Kehadiran Pada Pertemuan Ilmiah', 'Jumlah Undangan yang Diharapkan Hadir', 'activity',
  '{"code_2027": "IND2027-R15-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Hadir (Mengisi Daftar Hadir & Mengikuti Acara) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Hadir (Sedang Melakukan Tindakan Cito / Operasi Emergency) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Hadir (Sakit / Cuti Resmi / Dinas Luar dengan Surat Tugas) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Hadir (Sedang Visite / Pelayanan Poli yang Overload - Ada Bukti) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Hadir (Tanpa Keterangan / Lupa / Absen) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Hadir (Bentrok dengan Jadwal Praktik Pribadi di Luar RS) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 18 (Neonatal Intensive Care Unit & Pediatrics High Dependency Unit) 18.1 [IND2027-R18-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 18, '18.1', 'Neonatal Intensive Care Unit & Pediatrics High Dependency Unit', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R18-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 18 (Neonatal Intensive Care Unit & Pediatrics High Dependency Unit) 18.2 [IND2027-R18-02]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 18, '18.2', 'Neonatal Intensive Care Unit & Pediatrics High Dependency Unit', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R18-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital dan Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital atau Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 18 (Neonatal Intensive Care Unit & Pediatrics High Dependency Unit) 18.3 [IND2027-R18-03]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 18, '18.3', 'Neonatal Intensive Care Unit & Pediatrics High Dependency Unit', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R18-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 18 (Neonatal Intensive Care Unit & Pediatrics High Dependency Unit) 18.4 [IND2027-R18-04]: Kejadian Unplanned Extubation (Lepas Ventilator/CPAP Tidak Sengaja)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 18, '18.4', 'Neonatal Intensive Care Unit & Pediatrics High Dependency Unit', 'Kejadian Unplanned Extubation (Lepas Ventilator/CPAP Tidak Sengaja)', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah kejadian terlepasnya selang ETT (Ventilator) atau Interface CPAP secara tidak sengaja (tercabut sendiri oleh bayi, tersenggol petugas, atau plester lepas) sebelum ada instruksi lepas dari dokte', 'Jumlah seluruh pasien yang terpasang Ventilator atau CPAP pada periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R18-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak Terjadi (Alat terpasang baik hingga jadwal sapih/extubasi terencana) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terjadi (Faktor Pasien: Bayi sangat aktif/agitatif \"Self-extubation\" meski fiksasi standar & sedasi masuk) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terjadi (Faktor Alat: Masalah perekat/plester tidak menempel pada kulit bayi yang lembab/rapuh) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terjadi (Faktor Petugas: Terlepas saat handling/mengganti posisi/suction/timbang berat badan) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Terjadi (Fiksasi Longgar/Tidak dicek berkala) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 18 (Neonatal Intensive Care Unit & Pediatrics High Dependency Unit) 18.5 [IND2027-R18-05]: Waktu Perawatan yang Panjang di NICU
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 18, '18.5', 'Neonatal Intensive Care Unit & Pediatrics High Dependency Unit', 'Waktu Perawatan yang Panjang di NICU', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah Pasien Selesai Perawatan Dari NICU yang Lebih Dari 14 Hari', 'Jumlah Pasien Pulang Pada Hari Tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R18-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Waktu Rawat Sesuai Target Klinis (Pulang saat kondisi stabil) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Waktu Rawat Panjang (Karena Faktor Medis: Prematuritas/BBLR mengejar target BB/Sepsis/Kelainan Bawaan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Waktu Rawat Panjang (Karena Menunggu Kamar Rawat Inap Biasa/Perina Penuh) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Waktu Rawat Panjang (Karena Faktor Sosial: Keluarga belum siap merawat/Ibu sakit/Masalah Biaya) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Waktu Rawat Panjang (Karena Dokter Penanggung Jawab Jarang Visite/Rencana Pulang Tertunda) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 18 (Neonatal Intensive Care Unit & Pediatrics High Dependency Unit) 18.6 [IND2027-R18-06]: Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 18, '18.6', 'Neonatal Intensive Care Unit & Pediatrics High Dependency Unit', 'Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R18-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP dan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.1 [IND2027-R19-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.1', 'Nifas Obstetrics & Gynecology', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R19-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.2 [IND2027-R19-02]: Tingkat Validitas Data Asesmen Awal Kebidanan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.2', 'Nifas Obstetrics & Gynecology', 'Tingkat Validitas Data Asesmen Awal Kebidanan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R19-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital dan Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital atau Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.3 [IND2027-R19-03]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.3', 'Nifas Obstetrics & Gynecology', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R19-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.4 [IND2027-R19-04]: Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.4', 'Nifas Obstetrics & Gynecology', 'Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R19-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP dan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.5 [IND2027-R19-05]: Diberikan antibiotik profilaksis menggunakan sefazolin 2 gram IV (1 jam sebelum sayatan)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.5', 'Nifas Obstetrics & Gynecology', 'Diberikan antibiotik profilaksis menggunakan sefazolin 2 gram IV (1 jam sebelum sayatan)', '(IMP-Unit) Audit Medis Sectio Caesarea Elektif', 'IMP-Unit',
  '%', '>=', 80, '≥ 80%',
  'Jumlah pasien SC yang diberikan injeksi Sefazolin 2 gram IV dalam rentang waktu 0-60 menit sebelum insisi kulit', 'Jumlah seluruh pasien SC yang diamati dalam periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R19-05", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan Sefazolin 2 gr (30-60 menit sebelum insisi) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Diberikan Antibiotik Lain (Pasien Alergi Sefazolin/Gol. Sefalosporin) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Diberikan Sefazolin tapi Waktu Tidak Tepat (> 1 jam atau sesudah operasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diberikan Antibiotik Profilaksis (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.6 [IND2027-R19-06]: Dilakukan Inisiasi Menyusu Dini
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.6', 'Nifas Obstetrics & Gynecology', 'Dilakukan Inisiasi Menyusu Dini', '(IMP-Unit) Audit Medis Sectio Caesarea Elektif', 'IMP-Unit',
  '%', '>=', 80, '≥ 80%',
  'Jumlah ibu pasca SC yang berhasil melakukan IMD (kontak kulit ke kulit minimal 1 jam) di Kamar Operasi/RR', 'Jumlah persalinan SC dengan bayi lahir bugar (APGAR Score menit pertama ≥ 7)', 'patient_episode',
  '{"code_2027": "IND2027-R19-06", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan IMD (Ibu dan Bayi kontak kulit minimal 1 jam) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Kondisi Ibu Tidak Stabil/Perdarahan/HPP) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Kondisi Bayi Asfiksia/Butuh Resusitasi/Masuk NICU) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan (Ruangan Sibuk/Petugas Lupa/Bayi langsung dibersihkan) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.7 [IND2027-R19-07]: Dilakukan operasi dalam anestesi regional
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.7', 'Nifas Obstetrics & Gynecology', 'Dilakukan operasi dalam anestesi regional', '(IMP-Unit) Audit Medis Sectio Caesarea Elektif', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien SC yang dilakukan dengan anestesi regional (Spinal/Epidural)', 'Jumlah seluruh pasien SC yang diamati', 'patient_episode',
  '{"code_2027": "IND2027-R19-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Anestesi Regional (Spinal/Epidural) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Dilakukan Anestesi Umum/GA (Ada Kontraindikasi Regional: Trombositopenia/Masalah Tulang Belakang) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Dilakukan Anestesi Umum/GA (Gagal Spinal/Durasi Operasi Memanjang) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Dilakukan Anestesi Umum/GA (Tanpa Indikasi Medis/Hanya Permintaan Pasien) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.8 [IND2027-R19-08]: Dilakukan pemeriksaan hemostasis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.8', 'Nifas Obstetrics & Gynecology', 'Dilakukan pemeriksaan hemostasis', '(IMP-Unit) Audit Medis Sectio Caesarea Elektif', 'IMP-Unit',
  '%', '>=', 95, '≥ 95%',
  'Jumlah pasien SC yang memiliki hasil pemeriksaan hemostasis (PT/APTT atau CT/BT) lengkap dan terbaca sebelum operasi dimulai', 'Jumlah seluruh pasien SC yang diamati', 'patient_episode',
  '{"code_2027": "IND2027-R19-08", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Pemeriksaan Hemostasis (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Dilakukan (Sudah ada hasil valid dalam 24 jam terakhir) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan (Lupa/Tanpa Alasan) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.9 [IND2027-R19-09]: Indikasi SC sesuai pedoman POGI
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.9', 'Nifas Obstetrics & Gynecology', 'Indikasi SC sesuai pedoman POGI', '(IMP-Unit) Audit Medis Sectio Caesarea Elektif', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien SC yang diagnosis pra-bedahnya sesuai dengan daftar indikasi medis sectio caesarea menurut POGI (misal: Sungsang, Bekas SC, Gawat Janin, dll)', 'Jumlah seluruh tindakan SC yang dilakukan', 'patient_episode',
  '{"code_2027": "IND2027-R19-09", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Sesuai Indikasi POGI (CPD, Placenta Previa, Letak Lintang, Bekas SC >1, dll) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Sesuai Pedoman (Atas Permintaan Sendiri tanpa indikasi medis - Disetujui DPJP) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai Pedoman (Tanpa Indikasi Medis yang Jelas - Disetujui DPJP) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 19 (Nifas Obstetrics & Gynecology) 19.10 [IND2027-R19-10]: Waktu rawat Post SC-Elektif < 3 hari
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 19, '19.10', 'Nifas Obstetrics & Gynecology', 'Waktu rawat Post SC-Elektif < 3 hari', '(IMP-Unit) Audit Medis Sectio Caesarea Elektif', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien SC tanpa komplikasi yang pulang dalam waktu ≤ 3 hari (72 jam) perawatan', 'Jumlah seluruh pasien SC tanpa komplikasi yang pulang pada periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R19-10", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Lama Rawat ≤ 3 Hari (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Lama Rawat > 3 Hari (Ada Komplikasi Ibu: Infeksi/Hipertensi/HPP) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Lama Rawat > 3 Hari (Kondisi Bayi Perlu Perawatan/Menunggu Bayi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Lama Rawat > 3 Hari (Masalah Administrasi/Dokter Tidak Visite) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.1 [IND2027-R20-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.1', 'Perinatology & Neonatology', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R20-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.2 [IND2027-R20-02]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.2', 'Perinatology & Neonatology', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R20-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital dan Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital atau Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.3 [IND2027-R20-03]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.3', 'Perinatology & Neonatology', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R20-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.4 [IND2027-R20-04]: Kestabilan Kondisi Bayi Saat Ditransfer dari PONEK IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.4', 'Perinatology & Neonatology', 'Kestabilan Kondisi Bayi Saat Ditransfer dari PONEK IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah Bayi yang Ditransfer dari PONEK IGD Dalam Kondisi Stabil', 'Jumlah Bayi yang ditransfer dari PONEK IGD', 'patient_episode',
  '{"code_2027": "IND2027-R20-04", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Kondisi Stabil (Suhu, Nafas, & Nadi dalam batas normal saat diterima) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Kondisi Tidak Stabil (Faktor Penyakit Berat: Sepsis/Asfiksia Berat/PJB Biru - Memang belum stabil tapi harus masuk rawat intensif) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Kondisi Tidak Stabil (Hipotermia/Dingin: Akibat tidak menggunakan inkubator transport/Metode Kanguru yang benar) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Kondisi Tidak Stabil (Desaturasi/Biru: Oksigen habis saat transport/Slang terlepas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Kondisi Tidak Stabil (Hipoglikemia: Akibat penundaan transfer terlalu lama tanpa intake) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.5 [IND2027-R20-05]: Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.5', 'Perinatology & Neonatology', 'Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R20-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP dan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.6 [IND2027-R20-06]: Bayi tidak meninggal akibat asfiksia
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.6', 'Perinatology & Neonatology', 'Bayi tidak meninggal akibat asfiksia', '(IMP-Unit) Audit Medis Asfiksia Neonatorum', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Bayi Baru Lahir Dengan Asfiksia Neonatorum yang Tidak Meninggal', 'Jumlah Bayi Baru Lahir yang Terdiagnosa Asfiksia Neonatrum', 'patient_episode',
  '{"code_2027": "IND2027-R20-06", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Bayi Hidup/Pulang Perbaikan (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Bayi Meninggal (Kondisi Awal Sangat Buruk/Cacat Bawaan Mayor/Prematuritas Ekstrem) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Bayi Meninggal (Datang sudah DOA/Dead on Arrival atau Macerated Stillbirth) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Bayi Meninggal (Diduga akibat keterlambatan resusitasi/kesalahan alat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.7 [IND2027-R20-07]: Dilakukan Pemberian alat bantu nafas dengan ventilator kecuali bayi yang bernafas spontan
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.7', 'Perinatology & Neonatology', 'Dilakukan Pemberian alat bantu nafas dengan ventilator kecuali bayi yang bernafas spontan', '(IMP-Unit) Audit Medis Asfiksia Neonatorum', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Bayi Baru Lahir Dengan Asfiksia Neonatorum Terpasang  Ventilator', 'Jumlah Bayi Baru Lahir yang Terdiagnosa Asfiksia Neonatrum', 'patient_episode',
  '{"code_2027": "IND2027-R20-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan Ventilator/CPAP (Sesuai Indikasi Gagal Nafas) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Bayi Bernafas Spontan/Nafas Adekuat - Sesuai Pengecualian) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Keluarga Menolak Intubasi/DNR/Palliative Care) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Alat Ventilator Penuh/Rusak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diberikan (Indikasi (+) tapi tidak dipasang tanpa alasan jelas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.8 [IND2027-R20-08]: Dilakukan penilaian APGAR score (menit ke-1 hingga menit ke-5)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.8', 'Perinatology & Neonatology', 'Dilakukan penilaian APGAR score (menit ke-1 hingga menit ke-5)', '(IMP-Unit) Audit Medis Asfiksia Neonatorum', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Bayi Baru Lahir Dengan Asfiksia Neonatorum yang Dilakukan Penilaian APGAR', 'Jumlah Bayi Baru Lahir yang Terdiagnosa Asfiksia Neonatrum', 'patient_episode',
  '{"code_2027": "IND2027-R20-08", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tercatat Lengkap (Menit 1 & 5) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Tercatat Lengkap (Bayi meninggal < 5 menit/Rujuk keluar segera) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Tercatat Lengkap (Lupa/Tidak diisi di status) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.9 [IND2027-R20-09]: Dilakukan penilaian usaha nafas pada Bayi baru lahir
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.9', 'Perinatology & Neonatology', 'Dilakukan penilaian usaha nafas pada Bayi baru lahir', '(IMP-Unit) Audit Medis Asfiksia Neonatorum', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Bayi Baru Lahir Dengan Asfiksia Neonatorum yang Dilakukan Penilaian Usaha Nafas', 'Jumlah Bayi Baru Lahir yang Terdiagnosa Asfiksia Neonatrum', 'patient_episode',
  '{"code_2027": "IND2027-R20-09", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Penilaian & Terdokumentasi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Situasi Code Blue langsung RJP tanpa jeda asesmen formal) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan (Lupa/Tidak tertulis) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.10 [IND2027-R20-10]: Dilakukan Ventilasi Tekanan Positif (VTP) sebelum usia 1 menit (60 detik)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.10', 'Perinatology & Neonatology', 'Dilakukan Ventilasi Tekanan Positif (VTP) sebelum usia 1 menit (60 detik)', '(IMP-Unit) Audit Medis Asfiksia Neonatorum', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Bayi Baru Lahir Dengan Asfiksia Neonatorum yang Dilakukan VTP Sebelum Usia 1 Menit', 'Jumlah Bayi Baru Lahir yang Terdiagnosa Asfiksia Neonatrum', 'patient_episode',
  '{"code_2027": "IND2027-R20-10", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan VTP < 60 detik (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan VTP (Bayi Bugar/Nafas Spontan/Menangis Kuat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Dilakukan VTP > 60 detik (Kendala persiapan alat/SDM terlambat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan VTP padahal indikasi (Bayi Apnea/Megap-megap) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 20 (Perinatology & Neonatology) 20.11 [IND2027-R20-11]: Tidak ada kejadian HIE dari pemeriksaan skoring Thomson
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 20, '20.11', 'Perinatology & Neonatology', 'Tidak ada kejadian HIE dari pemeriksaan skoring Thomson', '(IMP-Unit) Audit Medis Asfiksia Neonatorum', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Bayi Baru Lahir Dengan Asfiksia Neonatorumyang Tidak Mengalami Hypoxic-Ischemic Encephalopathy Berdasarkan Skoring Thompson', 'Jumlah Bayi Baru Lahir yang Terdiagnosa Asfiksia Neonatrum', 'patient_episode',
  '{"code_2027": "IND2027-R20-11", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak Ada HIE / Skor Thomson Normal (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Ada HIE (Kasus Rujukan Datang sudah Buruk/Asfiksia Berat tak terhindarkan sejak intrauterin) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Ada HIE (Akibat keterlambatan/kesalahan penanganan resusitasi di RS) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 21 (Promosi Kesehatan Rumah Sakit) 21.1 [IND2027-R21-01]: Pelaksanaan Edukasi Pasien dan Keluarga
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 21, '21.1', 'Promosi Kesehatan Rumah Sakit', 'Pelaksanaan Edukasi Pasien dan Keluarga', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '>=', 80, '≥ 80%',
  'Jumlah pasien dengan catatan edukasi terintegrasi terisi lengkap', 'Jumlah pasien yang mendapatkan pelayanan lebih dari 2 jam di Ruangan Perawatan', 'patient_episode',
  '{"code_2027": "IND2027-R21-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Lengkap (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.1 [IND2027-R22-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.1', 'Rawat Inap Anak', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R22-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.2 [IND2027-R22-02]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.2', 'Rawat Inap Anak', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R22-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital dan Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital atau Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.3 [IND2027-R22-03]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.3', 'Rawat Inap Anak', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R22-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.4 [IND2027-R22-04]: Kegagalan Pemasangan Infus Via Vena Perifer > 2 Kali
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.4', 'Rawat Inap Anak', 'Kegagalan Pemasangan Infus Via Vena Perifer > 2 Kali', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '<=', 1, '≤ 1%',
  'Jumlah Pasien yang Mengalami Kegagalan Pemasangan Infus Via Vena Perifer Lebih Dari 2 Kali', 'Jumlah Pasien yang Membutuhkan Pemasangan Infus Via Vena Perifer', 'patient_episode',
  '{"code_2027": "IND2027-R22-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Infus Gagal Dipasang (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "1 Kali Percobaan (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 1, "label": "2 Kali Percobaan (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "3 Kali Percobaan (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "4 Kali Percobaan (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "5 Kali Percobaan (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "6 Kali Percobaan (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "7 Kali Percobaan (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.5 [IND2027-R22-05]: Kegagalan Memberikan Ketenangan Pada Pasien Anak
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.5', 'Rawat Inap Anak', 'Kegagalan Memberikan Ketenangan Pada Pasien Anak', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '<=', 5, '≤ 5%',
  'Jumlah Pasien Anak yang Tidak Mendapatkan Ketenangan Saat Mendapatkan Pelayanan', 'Jumlah Pasien Anak yang Mendapatkan Pelayanan', 'patient_episode',
  '{"code_2027": "IND2027-R22-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Tenang/Kooperatif selama tindakan dan perawatan (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pasien Menangis/Gelisah Wajar (Takut/Nyeri) tapi petugas sudah melakukan upaya distraksi/pendampingan orang tua (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pasien Gelisah/Rewel akibat kondisi patologis (Demam tinggi/Sesak/Kejang/Nyeri hebat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Menangis Histeris/Trauma akibat tindakan kasar/Petugas tidak ramah/Tanpa pendekatan yang sesuai (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.6 [IND2027-R22-06]: Kekosongan Linen Pada Hari Pertama Rawat Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.6', 'Rawat Inap Anak', 'Kekosongan Linen Pada Hari Pertama Rawat Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R22-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Terjadi Kekosongan Linen (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.7 [IND2027-R22-07]: Kekosongan Obat Selama Perawatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.7', 'Rawat Inap Anak', 'Kekosongan Obat Selama Perawatan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan Kekosongan Obat', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R22-07", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Obat (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Adanya Kekosongan Obat (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.8 [IND2027-R22-08]: Angka Kelengkapan Screening Gizi bagi Pasien Anak
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.8', 'Rawat Inap Anak', 'Angka Kelengkapan Screening Gizi bagi Pasien Anak', '(IMP-Unit) Program Nasional', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien Anak yang Dilakukan Screening Tinggi Badan, Berat Badan', 'Jumlah Pasien Anak yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R22-08", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": null, "label": "Pasien Berusia Diatas 5 Tahun Tidak Dilakukan Screening", "numerator": false, "denominator": false, "eligible": false}, {"code": 1, "label": "Tinggi Badan dan Berat Badan Sudah Diisi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Hanya Tinggi Badan Diisi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Hanya Berat Badan Diisi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tinggi Badan dan Berat Badan Tidak Terisi (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.9 [IND2027-R22-09]: Demam 2–7 hari dengan trombositopenia dan peningkatan hematokrit
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.9', 'Rawat Inap Anak', 'Demam 2–7 hari dengan trombositopenia dan peningkatan hematokrit', '(IMP-Unit) Audit Medis DBD', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien anak dengan demam 2–7 hari yang terbukti mengalami trombositopenia dan peningkatan hematokrit.', 'Jumlah seluruh pasien anak dengan demam 2–7 hari yang dirawat dan memenuhi kriteria pengamatan.', 'patient_episode',
  '{"code_2027": "IND2027-R22-09", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Demam 2–7 hari + trombositopenia + peningkatan hematokrit terkonfirmasi berdasarkan hasil laboratorium (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Demam 2–7 hari + trombositopenia + peningkatan hematokrit berdasarkan hasil laboratorium yang terdokumentasi lengkap (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Pemeriksaan laboratorium tidak dapat diselesaikan karena keterbatasan reagen atau gangguan alat laboratorium yang terdokumentasi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pemeriksaan laboratorium tidak dapat dilakukan karena pasien/keluarga menolak setelah diberikan penjelasan dan terdapat dokumentasi penolakan (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pemeriksaan laboratorium tidak dapat dilakukan karena kondisi klinis pasien tidak memungkinkan dan terdokumentasi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pemeriksaan laboratorium yang diperlukan tidak dilakukan meskipun terdapat indikasi klinis (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Hasil laboratorium menunjukkan kriteria tidak terpenuhi (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Hasil laboratorium telah tersedia tetapi kriteria tidak diidentifikasi atau tidak didokumentasikan (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.10 [IND2027-R22-10]: Pemeriksaan Darah Rutin (DR) minimal 1×/hari
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.10', 'Rawat Inap Anak', 'Pemeriksaan Darah Rutin (DR) minimal 1×/hari', '(IMP-Unit) Audit Medis DBD', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien anak dengan demam 2–7 hari, trombositopenia dan peningkatan hematokrit yang mendapatkan pemeriksaan Darah Rutin (DR) minimal 1× setiap hari selama masa pemantauan.', 'Jumlah seluruh pasien anak dengan demam 2–7 hari, trombositopenia dan peningkatan hematokrit yang dirawat dan memenuhi kriteria pengamatan.', 'patient_episode',
  '{"code_2027": "IND2027-R22-10", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pemeriksaan DR dilakukan ≥1 kali setiap 24 jam selama periode pemantauan yang ditetapkan (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Pemeriksaan DR dilakukan dengan interval <24 jam karena kebutuhan monitoring klinis yang lebih intensif (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Pemeriksaan DR tidak dapat dilakukan karena pasien menolak pengambilan spesimen dengan dokumentasi penolakan (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pemeriksaan DR tidak dapat dilakukan karena kondisi pasien tidak memungkinkan pengambilan spesimen dan telah didokumentasikan (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pemeriksaan DR tertunda karena gangguan sistem pelayanan laboratorium yang terdokumentasi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Interval pemeriksaan DR >24 jam tanpa alasan klinis atau administratif yang dapat dibenarkan (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pemeriksaan DR tidak dilakukan karena kelalaian atau kegagalan tindak lanjut petugas (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.11 [IND2027-R22-11]: Pemberian cairan kristaloid (NaCl 0,9% atau RL) minimal 500 cc / 8 jam
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.11', 'Rawat Inap Anak', 'Pemberian cairan kristaloid (NaCl 0,9% atau RL) minimal 500 cc / 8 jam', '(IMP-Unit) Audit Medis DBD', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien anak dengan demam 2–7 hari, trombositopenia dan peningkatan hematokrit yang mendapatkan cairan kristaloid NaCl 0,9% atau Ringer Laktat minimal 500 cc setiap 8 jam sesuai indikasi dan pemantauan klinis.', 'Jumlah seluruh pasien anak dengan demam 2–7 hari, trombositopenia dan peningkatan hematokrit yang dirawat dan memenuhi kriteria pengamatan.', 'patient_episode',
  '{"code_2027": "IND2027-R22-11", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "NaCl 0,9% diberikan ≥500 cc dalam setiap periode 8 jam sesuai rencana terapi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Ringer Laktat diberikan ≥500 cc dalam setiap periode 8 jam sesuai rencana terapi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Regimen cairan disesuaikan menjadi lebih rendah dari 500 cc/8 jam karena terdapat indikasi pembatasan cairan yang terdokumentasi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Regimen cairan diubah atau dihentikan karena terjadi perubahan kondisi klinis yang memerlukan modifikasi terapi dan terdokumentasi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terapi cairan tidak diberikan karena pasien/keluarga menolak setelah informed consent/edukasi dan terdokumentasi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Cairan kristaloid tidak diberikan atau diberikan <500 cc/8 jam tanpa indikasi pembatasan cairan (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pemberian cairan tidak sesuai instruksi terapi akibat kelalaian atau kegagalan pelaksanaan oleh petugas (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 22 (Rawat Inap Anak) 22.12 [IND2027-R22-12]: Tidak ada Dengue Shock Syndrome (DSS)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 22, '22.12', 'Rawat Inap Anak', 'Tidak ada Dengue Shock Syndrome (DSS)', '(IMP-Unit) Audit Medis DBD', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien anak dengan demam 2–7 hari, trombositopenia dan peningkatan hematokrit yang tidak mengalami Dengue Shock Syndrome (DSS) selama periode perawatan.', 'Jumlah seluruh pasien anak dengan demam 2–7 hari, trombositopenia dan peningkatan hematokrit yang dirawat dan memenuhi kriteria pengamatan.', 'patient_episode',
  '{"code_2027": "IND2027-R22-12", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak terjadi DSS selama episode perawatan (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak ditemukan tanda klinis dan hemodinamik yang memenuhi kriteria DSS selama pemantauan (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "DSS terjadi sebagai komplikasi perjalanan penyakit meskipun pemantauan dan tata laksana telah dilakukan sesuai standar serta tidak ditemukan keterlambatan pelayanan (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "DSS terjadi dan memerlukan eskalasi tata laksana, dengan seluruh tindakan respons klinis terdokumentasi sesuai kondisi pasien (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "DSS terjadi setelah terdapat keterlambatan pengenalan tanda perburukan yang seharusnya dapat diidentifikasi (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "DSS terjadi dengan keterlambatan atau ketidaksesuaian tata laksana terhadap kondisi klinis pasien (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 23 (Rawat Inap Bedah) 23.1 [IND2027-R23-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 23, '23.1', 'Rawat Inap Bedah', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R23-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 23 (Rawat Inap Bedah) 23.2 [IND2027-R23-02]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 23, '23.2', 'Rawat Inap Bedah', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R23-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital dan Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital atau Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 23 (Rawat Inap Bedah) 23.3 [IND2027-R23-03]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 23, '23.3', 'Rawat Inap Bedah', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R23-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 23 (Rawat Inap Bedah) 23.4 [IND2027-R23-04]: Kejadian Batal Operasi Karena Memburuknya Kondisi Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 23, '23.4', 'Rawat Inap Bedah', 'Kejadian Batal Operasi Karena Memburuknya Kondisi Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah Pasien yang Kondisinya Memburuk dan Dibatalkan Operasinya', 'Jumlah Pasien yang Direncanakan Menjalani Operasi', 'patient_episode',
  '{"code_2027": "IND2027-R23-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Operasi Terlaksana Sesuai Jadwal (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Batal Operasi (Kondisi Pasien Memburuk/Tidak Stabil/Tensi/Gula Darah tidak terkontrol - Demi Keselamatan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Batal Operasi (Pasien/Keluarga Berubah Pikiran/Menolak Tindakan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Batal Operasi (Masalah Admin/Kamar Operasi Penuh/Dokter Berhalangan/Alat Rusak) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 23 (Rawat Inap Bedah) 23.5 [IND2027-R23-05]: Pasien Bedah dengan Nyeri Terkontrol (Skala Nyeri < 4) dalam 24 Jam Pasca Operasi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 23, '23.5', 'Rawat Inap Bedah', 'Pasien Bedah dengan Nyeri Terkontrol (Skala Nyeri < 4) dalam 24 Jam Pasca Operasi', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien pasca bedah yang skala nyerinya tercatat < 4 (Nyeri Ringan) setelah intervensi manajemen nyeri dalam 24 jam pertama', 'Jumlah seluruh pasien pasca bedah yang diobservasi', 'patient_episode',
  '{"code_2027": "IND2027-R23-05", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Nyeri Terkontrol (Skala 0-3) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Nyeri Tidak Terkontrol (Skala ≥ 4) - Pasien dengan toleransi opioid tinggi/Riwayat penggunaan obat kronis (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Nyeri Tidak Terkontrol (Skala ≥ 4) - Pasien menolak pemberian analgetik (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Nyeri Tidak Terkontrol (Skala ≥ 4) - Pemberian analgetik tidak adekuat/Terlambat/Lupa (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 23 (Rawat Inap Bedah) 23.6 [IND2027-R23-06]: Kekosongan Linen Pada Hari Pertama Rawat Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 23, '23.6', 'Rawat Inap Bedah', 'Kekosongan Linen Pada Hari Pertama Rawat Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R23-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Terjadi Kekosongan Linen (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 23 (Rawat Inap Bedah) 23.7 [IND2027-R23-07]: Kekosongan Obat Selama Perawatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 23, '23.7', 'Rawat Inap Bedah', 'Kekosongan Obat Selama Perawatan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan Kekosongan Obat', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R23-07", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Obat (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Adanya Kekosongan Obat (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.1 [IND2027-R24-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.1', 'Rawat Inap Isolasi', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R24-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.2 [IND2027-R24-02]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.2', 'Rawat Inap Isolasi', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R24-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital dan Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital atau Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.3 [IND2027-R24-03]: Kesesuaian Terapi Oksigen dari IGD saat Transfer Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.3', 'Rawat Inap Isolasi', 'Kesesuaian Terapi Oksigen dari IGD saat Transfer Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah Pasien dengan Terapi Oksigen yang sesuai', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R24-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Sesuai (Mode & Flow Oksigen sama dengan instruksi IGD/Kondisi Stabil) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Sesuai (Oksigen dilepas/diturunkan karena saturasi membaik signifikan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Sesuai (Tabung Oksigen Transport Habis di jalan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Sesuai (Alat Oksigen Transport Rusak/Bocor mendadak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai (Lupa memasang oksigen saat transfer padahal indikasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai (Flow oksigen tidak adekuat/jauh di bawah kebutuhan) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.4 [IND2027-R24-04]: Kekosongan Linen Pada Hari Pertama Rawat Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.4', 'Rawat Inap Isolasi', 'Kekosongan Linen Pada Hari Pertama Rawat Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R24-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Terjadi Kekosongan Linen (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.5 [IND2027-R24-05]: Kekosongan Obat Selama Perawatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.5', 'Rawat Inap Isolasi', 'Kekosongan Obat Selama Perawatan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan Kekosongan Obat', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R24-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Obat (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Adanya Kekosongan Obat (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.6 [IND2027-R24-06]: Diberikan pemberian terapi OAT dalam bentuk lepasan atau KDT (Kombinasi Dosis Tepat)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.6', 'Rawat Inap Isolasi', 'Diberikan pemberian terapi OAT dalam bentuk lepasan atau KDT (Kombinasi Dosis Tepat)', '(IMP-Unit) Audit Medis Tuberkulosis', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien TB yang diresepkan OAT standar (Kombinasi Dosis Tetap atau Lepasan) sesuai berat badan', 'Jumlah seluruh pasien yang terdiagnosis TB dan memulai pengobatan', 'patient_episode',
  '{"code_2027": "IND2027-R24-06", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan OAT (KDT/Lepasan sesuai BB) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Menunggu hasil fungsi hati/ginjal - Curiga DILI/CKD) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Pasien Desaturasi Berat/Intubasi - Fokus Life Saving dulu) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diberikan (Stok Obat Kosong) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Diberikan tapi Dosis Tidak Tepat (Underdose/Overdose tanpa alasan) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.7 [IND2027-R24-07]: Dilakukan pemeriksaan sputum BTA 2x atau TCM (Tes Cepat Molekuler)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.7', 'Rawat Inap Isolasi', 'Dilakukan pemeriksaan sputum BTA 2x atau TCM (Tes Cepat Molekuler)', '(IMP-Unit) Audit Medis Tuberkulosis', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien terduga TB yang dilakukan pemeriksaan bakteriologis (BTA Mikroskopis 2x ATAU Tes Cepat Molekuler 1x', 'Jumlah seluruh pasien terduga (suspek) TB', 'patient_episode',
  '{"code_2027": "IND2027-R24-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan TCM atau BTA 2x (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Pasien Dry Cough/Tidak ada dahak - Gagal Induksi Sputum) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Alat TCM Rusak/Cartridge Habis/Reagen Kosong) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan (Dokter Lupa Order/Perawat Lupa Ambil Sampel) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Hanya Dilakukan BTA 1x (Tidak lengkap) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.8 [IND2027-R24-08]: Dilakukan pencatatan di Sistem Informasi TB (SITB)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.8', 'Rawat Inap Isolasi', 'Dilakukan pencatatan di Sistem Informasi TB (SITB)', '(IMP-Unit) Audit Medis Tuberkulosis', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien TB yang datanya terinput lengkap di aplikasi SITB (Nasional)', 'Jumlah seluruh pasien TB yang diobati di RS', 'patient_episode',
  '{"code_2027": "IND2027-R24-08", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tercatat di SITB (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Belum Tercatat (Gangguan Server SITB Pusat/Internet Down) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Belum Tercatat (Pasien masih suspect/Belum tegak diagnosa pasti) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Tercatat (Petugas Lupa Input/Kelalaian Admin) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 24 (Rawat Inap Isolasi) 24.9 [IND2027-R24-09]: Gejala TB baik respirasi maupun sistemik menghilang (batuk berkurang, demam menghilang, dan nafsu makan membaik)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 24, '24.9', 'Rawat Inap Isolasi', 'Gejala TB baik respirasi maupun sistemik menghilang (batuk berkurang, demam menghilang, dan nafsu makan membaik)', '(IMP-Unit) Audit Medis Tuberkulosis', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien TB fase intensif (akhir bulan ke-2) yang menyatakan batuk berkurang, demam hilang, dan nafsu makan membaik', 'Jumlah seluruh pasien TB yang dievaluasi pada akhir fase intensif', 'patient_episode',
  '{"code_2027": "IND2027-R24-09", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Gejala Membaik (Batuk berkurang, Demam turun, Nafsu makan naik) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Gejala Menetap/Memburuk (Curiga TB RO/MDR atau Non-Tuberculous Mycobacteria) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Gejala Menetap/Memburuk (Ada Komorbid Berat: HIV/Diabetes Tak Terkontrol/Malnutrisi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Gejala Menetap (Akibat kepatuhan minum obat rendah/Dosis tidak adekuat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.1 [IND2027-R25-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.1', 'Rawat Inap Penyakit Dalam', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R25-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.2 [IND2027-R25-02]: Kepatuhan Terhadap Clinical Pathway
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.2', 'Rawat Inap Penyakit Dalam', 'Kepatuhan Terhadap Clinical Pathway', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '=', 100, '100%',
  'Jumlah Pelayanan Oleh PPA yang Sesuai Dengan Clinical Pathway', 'Jumlah Seluruh Pelayanan Oleh PPA Pada Clinical Pathway yang Diobservasi', 'patient_episode',
  '{"code_2027": "IND2027-R25-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Patuh Seluruh Tatalaksana CP (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Patuh Sebagian Tatalaksana CP (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Patuh Tatalaksana CP Sama Sekali (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Belum Tersedia CP untuk Diagnosa Ini", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.3 [IND2027-R25-03]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.3', 'Rawat Inap Penyakit Dalam', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R25-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital dan Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital atau Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.4 [IND2027-R25-04]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.4', 'Rawat Inap Penyakit Dalam', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R25-04", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.5 [IND2027-R25-05]: Kekosongan Linen Pada Hari Pertama Rawat Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.5', 'Rawat Inap Penyakit Dalam', 'Kekosongan Linen Pada Hari Pertama Rawat Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R25-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Terjadi Kekosongan Linen (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.6 [IND2027-R25-06]: Kekosongan Obat Selama Perawatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.6', 'Rawat Inap Penyakit Dalam', 'Kekosongan Obat Selama Perawatan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan Kekosongan Obat', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R25-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Obat (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Adanya Kekosongan Obat (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.7 [IND2027-R25-07]: Dilakukan pemeriksaan fungsi ginjal, penghitungan eGFR dan pemeriksaan kimia darah
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.7', 'Rawat Inap Penyakit Dalam', 'Dilakukan pemeriksaan fungsi ginjal, penghitungan eGFR dan pemeriksaan kimia darah', '(IMP-Unit) Audit Medis Penyakit Ginjal Tahap Akhir', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien CKD/PGTA yang diperiksa ureum, kreatinin, elektrolit, dan dihitung nilai eGFR-nya di rekam medis', 'Jumlah seluruh pasien CKD/PGTA yang dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R25-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Lengkap & Tercatat eGFR (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Lupa order/Tidak dihitung eGFR) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Pasien menolak/Alat Lab Rusak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.8 [IND2027-R25-08]: Dilakukan pemeriksaan USG selama perawatan kecuali telah dilakukan pemeriksaan sebelumnya tidak lebih dari 6 bulan
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.8', 'Rawat Inap Penyakit Dalam', 'Dilakukan pemeriksaan USG selama perawatan kecuali telah dilakukan pemeriksaan sebelumnya tidak lebih dari 6 bulan', '(IMP-Unit) Audit Medis Penyakit Ginjal Tahap Akhir', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien CKD yang dilakukan USG Ginjal saat rawat inap (ATAU sudah membawa hasil USG < 6 bulan yang valid)', 'Jumlah seluruh pasien CKD yang dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R25-08", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan USG / Ada hasil USG < 6 bulan (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan (Padahal tidak ada data USG sebelumnya) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Pasien tidak stabil/Menolak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.9 [IND2027-R25-09]: Dilakukan terapi pengganti ginjal hemodialisis maksimal 1 x 48 jam, kecuali pada RS yang dapat melakukan
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.9', 'Rawat Inap Penyakit Dalam', 'Dilakukan terapi pengganti ginjal hemodialisis maksimal 1 x 48 jam, kecuali pada RS yang dapat melakukan', '(IMP-Unit) Audit Medis Penyakit Ginjal Tahap Akhir', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan indikasi HD Cito/Urgent yang mendapatkan layanan HD dalam waktu ≤ 48 jam sejak diputuskan dokter', 'Jumlah seluruh pasien dengan indikasi HD Cito/Urgent', 'patient_episode',
  '{"code_2027": "IND2027-R25-09", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Dilakukan HD > 48 jam (Antrian tanpa triase/Lambat lapor) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Dilakukan HD > 48 jam (Menunggu keluarga/Hemodinamik tidak stabil) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 1, "label": "Dilakukan HD ≤ 48 jam sejak indikasi tegak (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Dirujuk ke RS lain karena slot penuh) (Code 2)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.10 [IND2027-R25-10]: Perbaikan kondisi klinis yang berkaitan dengan komplikasi PGTA
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.10', 'Rawat Inap Penyakit Dalam', 'Perbaikan kondisi klinis yang berkaitan dengan komplikasi PGTA', '(IMP-Unit) Audit Medis Penyakit Ginjal Tahap Akhir', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien PGTA yang pulang dengan perbaikan keluhan utama (sesak berkurang, edema berkurang)', 'Jumlah seluruh pasien PGTA dengan komplikasi yang dipulangkan', 'patient_episode',
  '{"code_2027": "IND2027-R25-10", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Klinis Membaik saat pulang (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Klinis Memburuk (Penanganan tidak adekuat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Klinis Tetap/Memburuk (Pulang APS/Rujuk/Terminal) (Code 2)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.11 [IND2027-R25-11]: Perbaikan parameter laboratoris
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.11', 'Rawat Inap Penyakit Dalam', 'Perbaikan parameter laboratoris', '(IMP-Unit) Audit Medis Penyakit Ginjal Tahap Akhir', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien yang hasil laboratorium pulangnya membaik dibanding saat masuk (misal: Ureum turun, Kalium normal)', 'Jumlah seluruh pasien yang dirawat dengan gangguan parameter lab tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R25-11", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Lab Membaik (Ureum/Kreatinin turun/Kalium normal) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Lab Tetap/Memburuk (Kondisi Hiperkatabolik/Sepsis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Lab Tetap/Memburuk (Resep HD tidak adekuat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.12 [IND2027-R25-12]: Tatalaksana Anemia
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.12', 'Rawat Inap Penyakit Dalam', 'Tatalaksana Anemia', '(IMP-Unit) Audit Medis Penyakit Ginjal Tahap Akhir', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien Penyakit Ginjal Tahap Akhir (PGTA) dengan diagnosis penyerta Anemia yang mencapai target luaran klinis (clinical outcome) berupa kadar Hemoglobin ≥ 10 g/d', 'Jumlah seluruh populasi pasien Penyakit Ginjal Tahap Akhir (PGTA) dengan diagnosis penyerta Anemia yang dirawat inap (eligible population)', 'patient_episode',
  '{"code_2027": "IND2027-R25-12", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Target Tercapai (Hb ≥ 10 g/dL) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Hb < 10) - Risiko Overload Cairan/Edema Paru (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Hb < 10) - Menunggu Efek Terapi ESA/Besi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Hb < 10) - Stok Darah Kosong/Golongan Darah Langka (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Hb < 10) - Pasien Menolak Transfusi/Pulang Paksa (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Target Tidak Tercapai (Hb < 10) - Dokter Tidak Merencanakan Transfusi/Terapi (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Target Tidak Tercapai (Hb < 10) - Dosis Transfusi Inadekuat/Underdose (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.13 [IND2027-R25-13]: Diberikan komponen darah (PRC, Trombosit atau FFP) dengan indikasi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.13', 'Rawat Inap Penyakit Dalam', 'Diberikan komponen darah (PRC, Trombosit atau FFP) dengan indikasi', '(IMP-Unit) Audit Medis Sirosis', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien sirosis dengan perdarahan varises esofagus yang diberikan komponen darah (PRC, trombosit, atau FFP) sesuai indikasi klinis (misalnya Hb rendah, trombositopenia signifikan, atau gangguan koagulasi).', 'Jumlah seluruh pasien sirosis dengan perdarahan varises esofagus yang dirawat.', 'patient_episode',
  '{"code_2027": "IND2027-R25-13", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Transfusi Diberikan Sesuai Indikasi (Hb/Trombosit Target Tercapai) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Transfusi (Stok Darah Kosong di UTD/PMI - Keluarga sudah diedukasi cari donor) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Transfusi (Pasien/Keluarga Menolak Transfusi - Ada Form Penolakan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Transfusi (Pasien Stabil/Perdarahan Minor - Tidak butuh transfusi masif) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Transfusi (Kelalaian DPJP - Indikasi ada tapi instruksi tidak dibuat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.14 [IND2027-R25-14]: Diberikan obat vasoaktif (somatostatin)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.14', 'Rawat Inap Penyakit Dalam', 'Diberikan obat vasoaktif (somatostatin)', '(IMP-Unit) Audit Medis Sirosis', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien sirosis dengan perdarahan varises esofagus yang mendapat terapi vasoaktif (somatostatin)', 'Jumlah seluruh pasien sirosis dengan perdarahan varises esofagus yang dirawat.', 'patient_episode',
  '{"code_2027": "IND2027-R25-14", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan Somatostatin/Octreotide (Dosis Awal Bolus + Maintenance) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Kekosongan Obat di Farmasi RS/Nasional) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Ada Kontraindikasi Medis Spesifik/Alergi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diberikan (Lupa/Tidak Tahu Protokol) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.15 [IND2027-R25-15]: Dilakukan pemeriksaan darah perifer lengkap, PT, APTT dan fibrinogen
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.15', 'Rawat Inap Penyakit Dalam', 'Dilakukan pemeriksaan darah perifer lengkap, PT, APTT dan fibrinogen', '(IMP-Unit) Audit Medis Sirosis', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien sirosis dengan perdarahan varises esofagus yang dilakukan pemeriksaan darah perifer lengkap, PT, APTT, dan fibrinogen.', 'Jumlah seluruh pasien sirosis dengan perdarahan varises esofagus yang dirawat.', 'patient_episode',
  '{"code_2027": "IND2027-R25-15", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pemeriksaan Lengkap Dilakukan (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Reagen Fibrinogen/Koagulasi Kosong/Alat Error) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Sampel Lisis/Beku - Perlu ambil ulang tapi pasien menolak/sulit vena) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Lupa Order Lab) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.16 [IND2027-R25-16]: Dilakukan pemeriksaan Esofagogastrodeudenoskopy dan dilakukan endoskopi terapeutik dalam bentuk ligase varises dan injeksi cyano akrilat
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.16', 'Rawat Inap Penyakit Dalam', 'Dilakukan pemeriksaan Esofagogastrodeudenoskopy dan dilakukan endoskopi terapeutik dalam bentuk ligase varises dan injeksi cyano akrilat', '(IMP-Unit) Audit Medis Sirosis', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien sirosis dengan perdarahan varises esofagus yang dilakukan esofagogastroduodenoskopi (EGD) dan terapi endoskopi (ligasi varises atau injeksi cyanoacrylate).', 'Jumlah seluruh pasien sirosis dengan perdarahan varises esofagus yang dirawat.', 'patient_episode',
  '{"code_2027": "IND2027-R25-16", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirujuk ke RS Tipe B/A (Untuk Ligasi/Skleroterapi) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Dirujuk (Perdarahan Berhenti Spontan & Pasien Memilih Rawat Konservatif di RS ini) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dirujuk (Kondisi Not Transportable / Syok Berat / Coma - Risiko kematian di jalan tinggi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dirujuk (Pasien/Keluarga Menolak Rujuk / Masalah Biaya/Jaminan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dirujuk (RS Rujukan Penuh/Menolak Transfer) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dirujuk (Dokter tidak merencanakan rujukan padahal indikasi ligasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Tidak Ada Indikasi Ligasi", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.17 [IND2027-R25-17]: HB >10mg/dl saat pulang
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.17', 'Rawat Inap Penyakit Dalam', 'HB >10mg/dl saat pulang', '(IMP-Unit) Audit Medis Sirosis', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien sirosis dengan perdarahan varises esofagus yang memiliki kadar Hb >10 mg/dl saat pulang.', 'Jumlah seluruh pasien sirosis dengan perdarahan varises esofagus yang pulang hidup dari perawatan.', 'patient_episode',
  '{"code_2027": "IND2027-R25-17", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Target Hb Tercapai (> 10 g/dL) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Target Hb 7-9 g/dL (Strategi Transfusi Restriktif - Sesuai pertimbangan klinis DPJP) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Target Belum Tercapai (Pasien Dirujuk dengan Hb rendah karena butuh penanganan Cito) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Stok Darah Sulit Didapat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Target Tidak Tercapai (Pulang Paksa/APS sebelum tuntas) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Target Tidak Tercapai (Dipulangkan Dokter padahal Hb masih rendah tanpa alasan) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 25 (Rawat Inap Penyakit Dalam) 25.18 [IND2027-R25-18]: Perdarahan berhenti secara klinis (tidak ada hematemesis atau melena) saat pulang
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 25, '25.18', 'Rawat Inap Penyakit Dalam', 'Perdarahan berhenti secara klinis (tidak ada hematemesis atau melena) saat pulang', '(IMP-Unit) Audit Medis Sirosis', 'IMP-Unit',
  '%', '>=', 95, '≥ 95%',
  'Jumlah pasien sirosis dengan perdarahan varises esofagus yang tidak menunjukkan hematemesis atau melena saat pulang.', 'Jumlah seluruh pasien sirosis dengan perdarahan varises esofagus yang pulang hidup dari perawatan.', 'patient_episode',
  '{"code_2027": "IND2027-R25-18", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Perdarahan Berhenti (Pulang Rawat Jalan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Perdarahan Belum Berhenti (Dirujuk ke RS Tipe A/B untuk tindakan lanjut) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Perdarahan Belum Berhenti (Meninggal Dunia di RS) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Perdarahan Belum Berhenti (Pulang Paksa/APS) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Perdarahan Belum Berhenti (Dipulangkan Dokter - Unsafe Discharge) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.1 [IND2027-R26-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.1', 'Rawat Inap Saraf', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R26-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.2 [IND2027-R26-02]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.2', 'Rawat Inap Saraf', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R26-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital dan Tingkat Kesadaran Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital atau Tingkat Kesadaran Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.3 [IND2027-R26-03]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.3', 'Rawat Inap Saraf', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R26-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.4 [IND2027-R26-04]: Kekosongan Linen Pada Hari Pertama Rawat Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.4', 'Rawat Inap Saraf', 'Kekosongan Linen Pada Hari Pertama Rawat Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R26-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Terjadi Kekosongan Linen (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.5 [IND2027-R26-05]: Kekosongan Obat Selama Perawatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.5', 'Rawat Inap Saraf', 'Kekosongan Obat Selama Perawatan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan Kekosongan Obat', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R26-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Obat (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Adanya Kekosongan Obat (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.6 [IND2027-R26-06]: Dilakukan pemeriksaan EKG 10 menit sejak pasien dengan keluhan nyeri dada datang di IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.6', 'Rawat Inap Saraf', 'Dilakukan pemeriksaan EKG 10 menit sejak pasien dengan keluhan nyeri dada datang di IGD', '(IMP-Unit) Audit Medis STEMI', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien dengan keluhan nyeri dada kardiak yang dilakukan pemeriksaan EKG dalam waktu ≤ 10 menit sejak kedatangan (Triase)', 'Jumlah seluruh pasien yang datang ke IGD dengan keluhan nyeri dada kardiak (chest pain)', 'patient_episode',
  '{"code_2027": "IND2027-R26-06", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Sudah Dilakukan di IGD (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan di IGD karena Terkendala Alat/Kondisi Pasien Tidak Memungkinkan (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Dilakukan di Rawat Inap Ini (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan di IGD karena Tidak Ada Instruksi (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.7 [IND2027-R26-07]: Ditetapkan Stratifikasi Berdasarkan Kelas Killip
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.7', 'Rawat Inap Saraf', 'Ditetapkan Stratifikasi Berdasarkan Kelas Killip', '(IMP-Unit) Audit Medis STEMI', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien STEMI yang tercatat klasifikasi Killip-nya (I, II, III, atau IV) pada rekam medis saat asesmen awal', 'Jumlah seluruh pasien dengan diagnosis kerja STEMI', 'patient_episode',
  '{"code_2027": "IND2027-R26-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Kilip I (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Kilip II (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Kilip III (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Kilip IV (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Tercatat (Pasien DOA/Arrest saat datang) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Tercatat (Lupa mengisi rekam medis) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.8 [IND2027-R26-08]: Intervensi Koroner Perkutan Primer Dengan Door To Ballon ≤ 90 Menit Kecuali Pada Infark Onset > 12 Jam Atau Post Fibrinolitik (Failed Atau Rescuepci)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.8', 'Rawat Inap Saraf', 'Intervensi Koroner Perkutan Primer Dengan Door To Ballon ≤ 90 Menit Kecuali Pada Infark Onset > 12 Jam Atau Post Fibrinolitik (Failed Atau Rescuepci)', '(IMP-Unit) Audit Medis STEMI', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien STEMI yang berhasil dilakukan pengembangan balon/wire (wire crossing) dalam waktu ≤ 90 menit', 'Jumlah seluruh pasien STEMI yang dilakukan tindakan Primary PC', 'patient_episode',
  '{"code_2027": "IND2027-R26-08", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Door to Balloon ≤ 90 Menit (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Door to Balloon > 90 Menit (Onset > 12 jam/Rescue PCI) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Door to Balloon > 90 Menit (Masalah Teknis Anatomi Sulit) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Door to Balloon > 90 Menit (Keterlambatan Tim/Admin) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.9 [IND2027-R26-09]: Revaskularisasi menggunakan agen fibrinolitik atau intervensi koroner perkutan primer kecuali onset > 12 jam
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.9', 'Rawat Inap Saraf', 'Revaskularisasi menggunakan agen fibrinolitik atau intervensi koroner perkutan primer kecuali onset > 12 jam', '(IMP-Unit) Audit Medis STEMI', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan diagnosis STEMI (Onset < 12 jam) yang mendapatkan terapi revaskularisasi (Fibrinolitik atau Primary PCI)', 'Jumlah seluruh pasien dengan diagnosis STEMI yang datang dengan onset < 12 jam (Kecuali yang memiliki kontraindikasi medis mutlak)', 'patient_episode',
  '{"code_2027": "IND2027-R26-09", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Revaskularisasi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Onset > 12 Jam) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Kontraindikasi Medis/Pasien Menolak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan (Fasilitas/SDM tidak siap padahal indikasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.10 [IND2027-R26-10]: LOS < 5 Hari Kecuali Killip III Dan IV
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.10', 'Rawat Inap Saraf', 'LOS < 5 Hari Kecuali Killip III Dan IV', '(IMP-Unit) Audit Medis STEMI', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien STEMI Killip I dan II yang dipulangkan (hidup) dengan lama rawat inap < 5 hari (0-4 hari)', 'Jumlah seluruh pasien STEMI Killip I dan II yang dipulangkan dalam keadaan Hidup', 'patient_episode',
  '{"code_2027": "IND2027-R26-10", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Hidup/Pulang Perbaikan (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Meninggal (Datang dengan Shock/Killip IV/Cardiac Arrest) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Meninggal (Diduga penanganan terlambat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.11 [IND2027-R26-11]: Pasien Tidak Meninggal Dunia di RS
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.11', 'Rawat Inap Saraf', 'Pasien Tidak Meninggal Dunia di RS', '(IMP-Unit) Audit Medis STEMI', 'IMP-Unit',
  '%', '>=', 95, '≥ 95%',
  'Jumlah pasien STEMI yang keluar dari rumah sakit dalam keadaan HIDUP (Pulang Atas Persetujuan Dokter, Pindah RS, atau Pulang APS)', 'Jumlah seluruh pasien STEMI yang dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R26-11", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Rawat < 5 Hari (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Rawat ≥ 5 Hari (Pasien Killip III/IV - Pengecualian) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Rawat ≥ 5 Hari (Killip I/II dengan Komplikasi/Komorbid) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Rawat ≥ 5 Hari (Killip I/II tanpa komplikasi - Admin/Sosial) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.12 [IND2027-R26-12]: Pasien Stroke Iskemik Dengan Onset <4,5 jam Mendapatkan Terapi rTPA intravena
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.12', 'Rawat Inap Saraf', 'Pasien Stroke Iskemik Dengan Onset <4,5 jam Mendapatkan Terapi rTPA intravena', '(IMP-Unit) Audit Medis Stroke', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien Stroke Iskemik Dengan Onset <4,5 jam Mendapatkan Terapi rTPA intravena', 'Jumlah Pasien Stroke Ischemic dengan Onset <4,5 Jam', 'patient_episode',
  '{"code_2027": "IND2027-R26-12", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan rTPA (Pasien Onset < 4,5 jam) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Ada Kontraindikasi: Perdarahan/Riwayat Operasi/Tensi Tinggi Bandel) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Pasien/Keluarga Menolak Tindakan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Onset Nyeri tidak jelas/Wake up stroke tanpa DWI MRI) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diberikan (Obat Kosong/Dokter tidak aware) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.13 [IND2027-R26-13]: Pasien Stroke Iskemik dilakukan Pemeriksaan CT Scan Kepala Non Kontras ≤ 30 Menit
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.13', 'Rawat Inap Saraf', 'Pasien Stroke Iskemik dilakukan Pemeriksaan CT Scan Kepala Non Kontras ≤ 30 Menit', '(IMP-Unit) Audit Medis Stroke', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien Stroke Iskemik dilakukan Pemeriksaan CT Scan Kepala Non Kontras ≤ 30 Menit', 'Jumlah Pasien Stroke Ischemic Dengan Instruksi CT-Scan Kepala Non Kontras', 'patient_episode',
  '{"code_2027": "IND2027-R26-13", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan CT Scan ≤ 30 Menit (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Dilakukan CT Scan > 30 Menit (Pasien tidak stabil/Perlu resusitasi jalan napas dulu) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Dilakukan CT Scan > 30 Menit (Antrian Radiologi Penuh/Alat Maintenance) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Dilakukan CT Scan > 30 Menit (Keterlambatan Admin/Transport) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan CT Scan (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.14 [IND2027-R26-14]: Pasien Stroke Iskemik mendapat terapi antiplatelets dan/antikoagulan
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.14', 'Rawat Inap Saraf', 'Pasien Stroke Iskemik mendapat terapi antiplatelets dan/antikoagulan', '(IMP-Unit) Audit Medis Stroke', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien Stroke Iskemik mendapat terapi antiplatelets dan/antikoagulan', 'Jumlah Pasien Stroke Ischemic', 'patient_episode',
  '{"code_2027": "IND2027-R26-14", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan Antiplatelet/Antikoagulan (Sesuai Indikasi) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Ada risiko perdarahan tinggi/Trombositopenia berat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Pasien direncanakan tindakan operatif segera) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diberikan (Lupa/Tanpa alasan jelas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.15 [IND2027-R26-15]: Pasien Stroke Iskemik Pulang dalam Kondisi Hidup
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.15', 'Rawat Inap Saraf', 'Pasien Stroke Iskemik Pulang dalam Kondisi Hidup', '(IMP-Unit) Audit Medis Stroke', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien Stroke Iskemik Pulang dalam Kondisi Hidup', 'Jumlah Pasien Stroke Ischemic', 'patient_episode',
  '{"code_2027": "IND2027-R26-15", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Hidup (Perbaikan/Stabil) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Meninggal (Akibat Herniasi Otak/Edema Serebri Masif yang tak terhindarkan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Meninggal (Akibat Komplikasi Medis yang berat/Komorbiditas) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Meninggal (Diduga akibat penanganan yang terlambat/tidak adekuat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 26 (Rawat Inap Saraf) 26.16 [IND2027-R26-16]: Pasien Stroke Iskemik Dengan Length Of Stay (LOS) < 7 Hari
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 26, '26.16', 'Rawat Inap Saraf', 'Pasien Stroke Iskemik Dengan Length Of Stay (LOS) < 7 Hari', '(IMP-Unit) Audit Medis Stroke', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien Stroke Iskemik Dengan Length Of Stay (LOS) < 7 Hari', 'Jumlah Pasien Stroke Ischemic', 'patient_episode',
  '{"code_2027": "IND2027-R26-16", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "LOS < 7 Hari (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "LOS ≥ 7 Hari (Ada Komplikasi: Pneumonia/Infeksi Saluran Kemih/Ulkus) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "LOS ≥ 7 Hari (Transformasi Hemoragik/Perburukan Neurologis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "LOS ≥ 7 Hari (Menunggu keluarga/Faktor Sosial/Admin) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.1 [IND2027-R27-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.1', 'Rawat Inap VIP', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 90, '≥ 90%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R27-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.2 [IND2027-R27-02]: Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.2', 'Rawat Inap VIP', 'Tingkat Validitas Data Asesmen Awal Keperawatan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada perawat tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R27-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tingkat Kesadaran Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Status Nutrisi/Diet Salah Input (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.3 [IND2027-R27-03]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.3', 'Rawat Inap VIP', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R27-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.4 [IND2027-R27-04]: Ketidaksesuaian Pengkajian Awal IGD Terhadap Diagnosa Medis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.4', 'Rawat Inap VIP', 'Ketidaksesuaian Pengkajian Awal IGD Terhadap Diagnosa Medis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah pasien dengan pengkajian awal IGD yang tidak sesuai terhadap diagnosa medis', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R27-04", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diagnosa Sesuai/Relevan (Diagnosa IGD sama atau berhubungan erat dengan Diagnosa Rawat Inap) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Diagnosa Tidak Sesuai (Perubahan kondisi klinis yang cepat/Evolusi penyakit pasca masuk rawat inap) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Diagnosa Tidak Sesuai (Diagnosa IGD adalah Diagnosa Banding yang wajar berdasarkan data terbatas saat itu) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Diagnosa Tidak Sesuai (Akibat Anamnesis/Pemeriksaan Fisik IGD tidak adekuat/Salah Interpretasi) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Diagnosa Tidak Sesuai (Salah identifikasi masalah prioritas) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.5 [IND2027-R27-05]: Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.5', 'Rawat Inap VIP', 'Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R27-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP dan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.6 [IND2027-R27-06]: Kekosongan Obat Selama Perawatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.6', 'Rawat Inap VIP', 'Kekosongan Obat Selama Perawatan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan Kekosongan Obat', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R27-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Ada obat yang kosong selama perawatan (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak ada obat kosong selama perawatan (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.7 [IND2027-R27-07]: Diberikan Perawatan Kaki Komprehensif
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.7', 'Rawat Inap VIP', 'Diberikan Perawatan Kaki Komprehensif', '(IMP-Unit) Audit Medis Diabetes Mellitus', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien yang Diberikan Perawatan Kaki Komprehensif', 'Jumlah Pasien yang Memerlukan Perawatan Kaki Komprehensif', 'patient_episode',
  '{"code_2027": "IND2027-R27-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan Perawatan Kaki Lengkap (Wound care/Edukasi/Off-loading) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Diberikan (Luka Sembuh/Tidak ada luka aktif) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Pasien Menolak tindakan debridement/perawatan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Dirujuk ke RS lain untuk tindakan bedah vaskular) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diberikan (Kelalaian petugas/Jarang ganti verban) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Tidak Memerlukan Perawatan Kaki", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.8 [IND2027-R27-08]: Diberikan Terapi Untuk Kontrol Metabolic
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.8', 'Rawat Inap VIP', 'Diberikan Terapi Untuk Kontrol Metabolic', '(IMP-Unit) Audit Medis Diabetes Mellitus', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien yang Dilakukan Terapi Kontrol Metabolik', 'Jumlah Pasien yang Memerlukan Terapi Kontrol Metabolik', 'patient_episode',
  '{"code_2027": "IND2027-R27-08", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan Terapi Lengkap (Insulin/OAD, Statin, Koreksi Albumin/Anemia) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Diberikan (Parameter Lab Normal/Terkontrol - Sesuai Pengecualian) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Indikasi (+) tapi Tidak Terapi (Ada Kontraindikasi/Alergi Obat/Gagal Ginjal Berat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Indikasi (+) tapi Tidak Terapi (Pasien Menolak Obat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Indikasi (+) tapi Tidak Terapi (Lupa/Tanpa alasan medis) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.9 [IND2027-R27-09]: Dilakukan Pemeriksaan Ankle Brachial Index
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.9', 'Rawat Inap VIP', 'Dilakukan Pemeriksaan Ankle Brachial Index', '(IMP-Unit) Audit Medis Diabetes Mellitus', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien yang Dilakukan Pemeriksaan Ankle Brachial Index', 'Jumlah Pasien yang Harusnya Dilakukan Pemeriksaan Ankle Brachial Indeks', 'patient_episode',
  '{"code_2027": "IND2027-R27-09", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Pemeriksaan ABI (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Nyeri hebat pada kaki/Luka luas di area manset) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Adanya DVT/Trombosis Vena Dalam) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Alat Doppler rusak/tidak tersedia) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan (Tanpa alasan jelas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Tidak dilakukan (Tidak ada intruksi DPJP atau indikasi)", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.10 [IND2027-R27-10]: Dilakukan Pengkajian PEDIS*
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.10', 'Rawat Inap VIP', 'Dilakukan Pengkajian PEDIS*', '(IMP-Unit) Audit Medis Diabetes Mellitus', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien yang Dilakukan Pengkajian PEDIS', 'Jumlah Pasien yang Harusnya Dilakukan PEDIS', 'patient_episode',
  '{"code_2027": "IND2027-R27-10", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Pengkajian PEDIS Lengkap (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Pasien tidak memiliki luka/ulkus - hanya risiko) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan (Pasien menolak pemeriksaan fisik) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Dilakukan (Lupa/Tidak tertulis di Rekam Medis) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Tidak dilakukan (Tidak ada intruksi DPJP atau indikasi)", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.11 [IND2027-R27-11]: Perbaikan Infeksi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.11', 'Rawat Inap VIP', 'Perbaikan Infeksi', '(IMP-Unit) Audit Medis Diabetes Mellitus', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien yang Mengalami Infeksi', 'JumlahPasien yang Mengalami Infeksi', 'patient_episode',
  '{"code_2027": "IND2027-R27-11", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Mengalami Perbaikan Infeksi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Pasien Tidak Mengalami Infeksi (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pasien Mengalami Infeksi yang Disebabkan Penyakit Lain (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Tidak Mengalami Perbaikan Infeksi (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.12 [IND2027-R27-12]: Tidak Diamputasi (Mayor atau Minor)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.12', 'Rawat Inap VIP', 'Tidak Diamputasi (Mayor atau Minor)', '(IMP-Unit) Audit Medis Diabetes Mellitus', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Pasien yang Tidak Diamputasi', 'Jumlah Pasien dengan Kemungkinan Amputasi', 'patient_episode',
  '{"code_2027": "IND2027-R27-12", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak Diamputasi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Dilakukan Amputasi (Indikasi Vital: Sepsis Berat/Gangren Gas/Unsalvageable) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Dilakukan Amputasi (Permintaan Pasien/Keluarga karena faktor sosial/ekonomi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Dilakukan Amputasi (Akibat Keterlambatan/Kesalahan Penanganan Medis) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Tidak dilakukan (Tidak ada intruksi DPJP atau indikasi)", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 27 (Rawat Inap VIP) 27.13 [IND2027-R27-13]: Angka Kejadian Hifema
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 27, '27.13', 'Rawat Inap VIP', 'Angka Kejadian Hifema', '(IMP-Unit) Program Nasional', 'IMP-Unit',
  '%', '<=', 5, '≤ 5%',
  'Jumlah pasien pasca operasi katarak/trauma yang mengalami Hifema (adanya darah di bilik mata depan)', 'Jumlah total operasi katarak/trauma yang dilakukan', 'patient_episode',
  '{"code_2027": "IND2027-R27-13", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Bilik Mata Depan (BMD) Jernih / Tidak Ada Hifema (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Hifema (Pasien Risiko Tinggi: Gangguan Pembekuan Darah / Pengencer Darah Rutin) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Hifema (Kasus Sulit: Rubeosis Iridis / Diabetes Berat / Pupil Kecil Perlu Retraktor) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Hifema (Pasien Trauma Pasca Operasi - Mengucek Mata / Terbentur) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Hifema (Akibat Cedera Iris / Iridodialisis saat Manuver Alat) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Hifema (Tanpa Penyulit Jelas - Sisa Korteks Bersih tapi Berdarah) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 28 (Satuan Pengawas Intern) 28.1 [IND2027-R28-01]: Persentase Penyelesaian Tindak Lanjut (TL) Temuan Audit
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 28, '28.1', 'Satuan Pengawas Intern', 'Persentase Penyelesaian Tindak Lanjut (TL) Temuan Audit', '(IMP-RS) Perbaikan Sistem', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah rekomendasi hasil audit internal yang telah selesai ditindaklanjuti (Status: Closed/Selesai)', 'Jumlah total rekomendasi hasil audit internal yang jatuh tempo penyelesaiannya pada periode tersebut', 'activity',
  '{"code_2027": "IND2027-R28-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "TL Selesai Tepat Waktu (Status: Closed) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "TL Belum Selesai (Proses Pengadaan Barang / Menunggu Anggaran Tahun Depan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "TL Belum Selesai (Menunggu Regulasi Eksternal / Pihak Ketiga) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "TL Belum Selesai (Unit Terkait Tidak Kooperatif / Mengabaikan Rekomendasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "TL Belum Selesai (Melewati Batas Waktu tanpa Alasan Valid) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 29 (Tim Investigasi) 29.1 [IND2027-R29-01]: Ketepatan Waktu Pelaporan Insiden Keselamatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 29, '29.1', 'Tim Investigasi', 'Ketepatan Waktu Pelaporan Insiden Keselamatan Pasien', '(IMP-RS) Manajemen Risiko', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah laporan insiden (KNC/KTD/KTC/Sentinel) dari unit IGD yang masuk ke Tim Investigasi dalam waktu ≤ 2x24 jam sejak kejadian/ditemukan', 'Jumlah seluruh laporan insiden yang diterima', 'event',
  '{"code_2027": "IND2027-R29-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Laporan Masuk Tepat Waktu (< 2x24 Jam) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Laporan Terlambat (Kendala Sipinter) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Laporan Terlambat (Investigasi Awal Rumit / Menunggu Bukti Tambahan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Laporan Terlambat (Ketakutan Melapor / Budaya Blaming) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Laporan Terlambat (Petugas Lupa Lapor / Menganggap Remeh Insiden) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 29 (Tim Investigasi) 29.2 [IND2027-R29-02]: Insiden Keselamatan Pasien yang Berkaitan dengan Kegagalan Identifikasi Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 29, '29.2', 'Tim Investigasi', 'Insiden Keselamatan Pasien yang Berkaitan dengan Kegagalan Identifikasi Pasien', '(IMP-RS) Sasaran Keselamatan Pasien', 'IMP-RS',
  '%', '=', 0, '0%',
  'Jumlah Insiden yang Disebabkan Gagalnya Melaksanakan Identifikasi Pasien', 'Jumlah seluruh laporan insiden yang diterima', 'event',
  '{"code_2027": "IND2027-R29-02", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Insiden Terjadi Tidak Terkait Gagal Identifikasi Pasien (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Insiden Terjadi Terkait Gagalnya Identifikasi Pasien (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 30 (Tim Koordinasi Pendidikan) 30.1 [IND2027-R30-01]: Kelengkapan Administrasi Mahasiswa Praktek Sejak Pengajuan Praktek Hingga Akhir Stase
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 30, '30.1', 'Tim Koordinasi Pendidikan', 'Kelengkapan Administrasi Mahasiswa Praktek Sejak Pengajuan Praktek Hingga Akhir Stase', '(IMP-RS) Penelitian Klinis dan Pendidikan Kedokteran', 'IMP-RS',
  '%', '=', 100, '100%',
  'umlah mahasiswa praktek yang menyelesaikan seluruh persyaratan administratif secara lengkap dan terverifikasi (meliputi dokumen prasyarat masuk, logbook kegiatan, laporan kasus/ilmiah, nilai ujian, hingga lembar bebas administrasi/clearance) pada saat mengakhiri masa stase', 'Jumlah seluruh mahasiswa yang telah menyelesaikan masa stase/rotasi klinik di rumah sakit pada periode evaluasi tersebut', 'activity',
  '{"code_2027": "IND2027-R30-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Administrasi Lengkap (Awal hingga Akhir) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Menunggu proses MOU/Legal Institusi - Faktor Eksternal) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Hasil Skrining Kesehatan/Serologi terlambat keluar dari Lab) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Mahasiswa belum bayar biaya praktek/Lupa setor berkas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Logbook/Target kompetensi tidak diisi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 30 (Tim Koordinasi Pendidikan) 30.2 [IND2027-R30-02]: Ketepatan Penggunaan Atribut Mahasiswa Selama Masa Praktek
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 30, '30.2', 'Tim Koordinasi Pendidikan', 'Ketepatan Penggunaan Atribut Mahasiswa Selama Masa Praktek', '(IMP-RS) Penelitian Klinis dan Pendidikan Kedokteran', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah sampel mahasiswa praktek yang terobservasi mengenakan atribut lengkap dan sesuai standar penampilan/seragam rumah sakit (meliputi: jas almamater/snelli, kartu identitas/name tag resmi, dan sepatu tertutup) saat dilakukan supervisi', 'Jumlah total sampel observasi harian atau berkala terhadap mahasiswa praktek yang dilakukan pada periode tersebut', 'activity',
  '{"code_2027": "IND2027-R30-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Atribut Selalu Lengkap & Sesuai Standar RS (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Ada Atribut Rusak/Hilang dan sedang dalam proses penggantian) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Pernah Lupa bawa Name Tag/Jas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Salah Kostum (Pernah Pakai Jeans/Kaos Oblong/Sandal/Rambut Gondrong tidak rapi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 30 (Tim Koordinasi Pendidikan) 30.3 [IND2027-R30-03]: Ketepatan Waktu Kehadiran Mahasiswa Selama Masa Praktek
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 30, '30.3', 'Tim Koordinasi Pendidikan', 'Ketepatan Waktu Kehadiran Mahasiswa Selama Masa Praktek', '(IMP-RS) Penelitian Klinis dan Pendidikan Kedokteran', 'IMP-RS',
  '%', '=', 95, '95%',
  'Jumlah log absensi kehadiran mahasiswa yang tercatat tepat waktu (datang sebelum atau tepat pada jam masuk dinas/kegiatan ilmiah yang ditetapkan) berdasarkan rekapitulasi data absensi (elektronik/manual)', 'Jumlah seluruh hari efektif dinas atau total log kewajiban absensi mahasiswa yang terdaftar pada periode berjalan', 'activity',
  '{"code_2027": "IND2027-R30-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Selalu Hadir Tepat Waktu (100% atau sesuai toleransi RS) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Pernah Terlambat/Absen (Sakit dengan Surat Dokter/Izin Duka) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pernah Terlambat/Absen (Tugas Institusi Pendidikan/Ujian Kampus - Ada Surat Tugas) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pernah Terlambat/Absen (Tanpa Keterangan/Alpha) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Sering Terlambat (Indisipliner berulang) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 30 (Tim Koordinasi Pendidikan) 30.4 [IND2027-R30-04]: Penilaian Sikap dan Perilaku Mahasiswa Selama Masa Praktek
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 30, '30.4', 'Tim Koordinasi Pendidikan', 'Penilaian Sikap dan Perilaku Mahasiswa Selama Masa Praktek', '(IMP-RS) Penelitian Klinis dan Pendidikan Kedokteran', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah Mahasiswa yang Menerima Pengaduan Terkait Sikap Dan Perilaku', 'Jumlah Mahasiswa yang Melakukan Praktek di Stase Rumah Sakit', 'activity',
  '{"code_2027": "IND2027-R30-04", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Perilaku Baik / Tidak ada catatan pelanggaran selama praktek (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Perilaku Cukup (Ada pelanggaran minor/Sudah dibina lisan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Perilaku Kurang (Pelanggaran Sedang: Tidak sopan/Konflik rekan - SP 1/2) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Perilaku Buruk (Pelanggaran Berat: Etik/Patient Safety/Asusila - Ditarik/Tidak Lulus) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 30 (Tim Koordinasi Pendidikan) 30.5 [IND2027-R30-05]: Penyelesaian Laporan Praktek Mahasiswa Pada Akhir Stase
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 30, '30.5', 'Tim Koordinasi Pendidikan', 'Penyelesaian Laporan Praktek Mahasiswa Pada Akhir Stase', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah mahasiswa yang mengumpulkan laporan kasus/praktek tepat waktu sebelum stase berakhir', 'Jumlah total mahasiswa yang menjalankan praktek klinik pada periode tersebut', 'activity',
  '{"code_2027": "IND2027-R30-05", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Laporan Selesai Tepat Waktu (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Laporan Terlambat (Menunggu tanda tangan Konsulen/Pembimbing yang cuti/sibuk) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Laporan Terlambat (Mahasiswa Sakit/Izin resmi menjelang deadline) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Laporan Terlambat (Kelalaian Mahasiswa/Manajemen waktu buruk) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Mengumpulkan Laporan (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 31 (Tim Pelayanan Human Immunodeficiency Virus) 31.1 [IND2027-R31-01]: Pemberian Kontrol ARV Lanjutan Tiap Bulan Oleh Dokter
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 31, '31.1', 'Tim Pelayanan Human Immunodeficiency Virus', 'Pemberian Kontrol ARV Lanjutan Tiap Bulan Oleh Dokter', '(IMP-Unit) Program Nasional', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah Pasien yang Diberikan Kontrol Tiap Bulan Oleh Dokter', 'Jumlah Pasien yang Diprogram Terapi ARV', 'patient_episode',
  '{"code_2027": "IND2027-R31-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Kontrol Rutin 1 Bulan (Tatap Muka & Edukasi Dokter) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Pemberian Obat 2-3 Bulan (Pasien Stabil / Viral Load Tertekan - Sesuai Protokol MMD) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Pemberian Obat 2-3 Bulan (Pasien Domisili Jauh / Kendala Akses - Demi Kepatuhan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pemberian Obat > 1 Bulan (Pasien Belum Stabil / Butuh Edukasi Intensif - Dokter Tidak Tatap Muka) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Kontrol (Obat Diwakilkan Keluarga Tanpa Alasan Jelas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 32 (Tim Pelayanan Keluarga Berencana Rumah Sakit) 32.1 [IND2027-R32-01]: Tidak Terjadi Komplikasi Penggunaan Alat Kontrasepsi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 32, '32.1', 'Tim Pelayanan Keluarga Berencana Rumah Sakit', 'Tidak Terjadi Komplikasi Penggunaan Alat Kontrasepsi', '(IMP-Unit) Program Nasional', 'IMP-Unit',
  '%', '=', 98, '98%',
  'Jumlah pasien yang tidak mengalami komplikasi penggunaan alat kontrasepsi', 'Jumlah pasien yang menggunakan alat kontrasepsi', 'patient_episode',
  '{"code_2027": "IND2027-R32-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak Terdapat Komplikasi Yang Disebabkan Oleh Penggunaan Alat Kontrasepsi (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Terdapat Komplikasi yang disebabkan oleh penggunaan alat kontrasepsi (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 33 (Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif) 33.1 [IND2027-R33-01]: Kelengkapan Tim Kegawatdaruratan di PONEK
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 33, '33.1', 'Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif', 'Kelengkapan Tim Kegawatdaruratan di PONEK', '(IMP-Unit) Program Nasional', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah kasus kegawatdaruratan obstetri dan neonatal di PONEK yang ditangani oleh tim resusitasi dengan formasi personel lengkap sesuai standar rumah sakit', 'Jumlah seluruh kasus kegawatdaruratan obstetri dan neonatal yang terjadi di unit PONEK pada periode evaluasi yang sama', 'patient_episode',
  '{"code_2027": "IND2027-R33-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tim Lengkap & Efektif (Formasi tim lengkap sesuai standar RS (minimal 4 peran utama: Leader, Airway, Circulation, Dokumentasi/Runner) + komunikasi Closed-Loop berjalan baik) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tim Merangkap Peran (Dapat Dimaklumi) (Tim berjumlah 3 orang karena keterbatasan SDM pada shift malam/libur, namun tindakan tetap terkoordinasi dan lancar) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tim Tidak Lengkap karena Overload (Terdapat >1 kasus emergensi bersamaan sehingga beberapa anggota tim harus merangkap tugas) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tim Tidak Lengkap - Keterlambatan Respon (Anggota tim terlambat datang setelah panggilan darurat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tim Tidak Lengkap - SDM Tidak Standby (Petugas tidak berada di area PONEK / sulit dihubungi saat emergensi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Kegagalan Fungsi Tim (Tidak ada Leader yang jelas, komunikasi tidak efektif, dokumentasi tidak real-time, atau kegagalan sirkulasi/akses IV) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Kekosongan Jadwal / Manajemen (Tidak ada petugas jaga sesuai jadwal yang telah disusun) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 33 (Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif) 33.2 [IND2027-R33-02]: Kejadian Ruptur Perineum Tingkat III dan IV pada Persalinan Normal
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 33, '33.2', 'Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif', 'Kejadian Ruptur Perineum Tingkat III dan IV pada Persalinan Normal', '(IMP-Unit) Program Nasional', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah ibu bersalin normal (tanpa bantuan vakum/forsep) yang mengalami robekan perineum hingga derajat III (mengenai sfingter ani) atau IV (mengenai mukosa rektum)', 'Jumlah seluruh ibu yang menjalani persalinan pervaginam spontan/normal', 'patient_episode',
  '{"code_2027": "IND2027-R33-02", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Aman (Perineum Utuh atau hanya Ruptur Derajat I - II) (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Ruptur Derajat III/IV (Faktor Ibu: Jaringan perineum sangat kaku / Oedema / Parut luka persalinan sebelumnya) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Ruptur Derajat III/IV (Faktor Janin: Makrosomia > 4000 gram / Malpresentasi tidak terduga) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Ruptur Derajat III/IV (Faktor Pasien: Mengedan terlalu kuat/tidak terkontrol dan tidak mengikuti instruksi penolong) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Ruptur Derajat III/IV (Faktor Teknis: Kegagalan manuver perineal support / Pimpinan persalinan kurang tepat) (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Ruptur Derajat III/IV (Faktor Teknis: Sudut atau indikasi tindakan episiotomi yang kurang tepat pada persalinan normal) (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 33 (Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif) 33.3 [IND2027-R33-03]: Kesesuaian Komunikasi Pra-Rujukan Maternal/Neonatal
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 33, '33.3', 'Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif', 'Kesesuaian Komunikasi Pra-Rujukan Maternal/Neonatal', '(IMP-Unit) Program Nasional', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien rujukan maternal/neonatal yang data klinis awalnya sudah dikomunikasikan secara lengkap dan diotorisasi melalui aplikasi SISRUTE (Sistem Rujukan Terintegrasi) sebelum pasien tiba di PONEK', 'Jumlah seluruh pasien maternal/neonatal yang masuk melalui rujukan dari faskes tingkat pertama atau RS lain', 'patient_episode',
  '{"code_2027": "IND2027-R33-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Sesuai (Data Klinis Lengkap & Diotorisasi via SISRUTE Sebelum Pasien Tiba) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai (Data klinis di SISRUTE tidak sesuai dengan kondisi aktual pasien saat tiba - Under-triage) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai (Faskes Perujuk langsung mengirim pasien tanpa konfirmasi apapun - Patient Dumping) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai (Faskes Perujuk menginput SISRUTE, tetapi pasien diberangkatkan sebelum mendapat persetujuan/otorisasi dari RS) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Sesuai (Kondisi pasien sangat gawat darurat sehingga Faskes Perujuk tidak sempat menginput sistem - Life Saving) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Sesuai (Server SISRUTE Pusat atau Jaringan Internet Down - Dibuktikan dengan komunikasi manual/telepon) (Code 2)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 33 (Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif) 33.4 [IND2027-R33-04]: Angka Keberhasilan Stabilisasi Pra-Rujukan (Khusus PONEK ke RS Tipe Lebih Tinggi)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 33, '33.4', 'Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif', 'Angka Keberhasilan Stabilisasi Pra-Rujukan (Khusus PONEK ke RS Tipe Lebih Tinggi)', '(IMP-Unit) Program Nasional', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien kritis maternal/neonatal yang dirujuk keluar (ke RS Tipe B/A) dalam kondisi tanda-tanda vital stabil (jalan napas aman, perdarahan terkontrol, terpasang akses cairan)', 'Jumlah seluruh pasien kritis maternal/neonatal yang dirujuk keluar dari RSUD', 'patient_episode',
  '{"code_2027": "IND2027-R33-04", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Stabil (Airway Paten, Perdarahan Terkontrol, Akses Cairan IV Lancar, TTV dalam Toleransi) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Stabil (Kelalaian Airway: Pasien penurunan kesadaran dirujuk tanpa proteksi jalan napas / intubasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Stabil (Kelalaian Circulation: Akses IV terlepas di perjalanan / Cairan habis tanpa cadangan / Darah tidak disiapkan) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Stabil (Kondisi perburukan klinis sangat cepat/Syok Ireversibel di luar kendali penanganan faskes saat ini) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Stabil (Pasien diberangkatkan terburu-buru tanpa upaya resusitasi cairan/obat awal yang adekuat) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Stabil (Perdarahan Masif Aktif yang mutlak membutuhkan tindakan operatif spesialis di RS Rujuan - Transfer for Life Saving) (Code 2)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 34 (Tim Pelayanan Onkologi) 34.1 [IND2027-R34-01]: Diberikan kemoterapi dengan regimen CMF atau CAF atau CEF atau golongan taxane Subtipe Luminal A pd stadium I, II, dan IIIa tidak diberikan kemoterapi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 34, '34.1', 'Tim Pelayanan Onkologi', 'Diberikan kemoterapi dengan regimen CMF atau CAF atau CEF atau golongan taxane Subtipe Luminal A pd stadium I, II, dan IIIa tidak diberikan kemoterapi', '(IMP-Unit) Audit Medis Carcinoma Mammae', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien Ca Mammae Stad I-IIIa yang terapinya SESUAI (yaitu: Luminal A tidak dikemo, sedangkan subtipe lain diberikan CMF/CAF/CEF/Taxane)', 'Jumlah seluruh pasien Ca Mammae Stadium I-IIIa yang ditangani', 'patient_episode',
  '{"code_2027": "IND2027-R34-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Diberikan Regimen CMF/CAF/CEF/Taxane (Sesuai Indikasi) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Diberikan Kemoterapi (Pasien Luminal A Stadium I-IIIa - Sesuai Pedoman) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Pasien Menolak/Drop Out) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diberikan (Kontraindikasi: ECOG Buruk/Gagal Organ/Hamil Trimester 1) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Diberikan Regimen Lain (Tidak Standar tanpa alasan jelas) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diberikan padahal Indikasi (Bukan Luminal A) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 34 (Tim Pelayanan Onkologi) 34.2 [IND2027-R34-02]: Dilakukan mastektomi dalam waktu kurang dari 5 minggu sejak penegakan diagnosis berdasarkan c TNM system
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 34, '34.2', 'Tim Pelayanan Onkologi', 'Dilakukan mastektomi dalam waktu kurang dari 5 minggu sejak penegakan diagnosis berdasarkan c TNM system', '(IMP-Unit) Audit Medis Carcinoma Mammae', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien yang menjalani mastektomi dengan waktu tunggu ≤ 5 minggu sejak diagnosis tegak (hasil PA keluar)', 'Jumlah seluruh pasien Ca Mammae yang dilakukan mastektomi pada periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R34-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Mastektomi Dilakukan ≤ 5 Minggu (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Mastektomi > 5 Minggu (Menunggu Perbaikan Kondisi Umum/Komorbid) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Mastektomi > 5 Minggu (Mendapat Kemoterapi Neoadjuvant Terlebih Dahulu) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Mastektomi > 5 Minggu (Antrian Kamar Operasi Penuh/Masalah Admin RS) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Dilakukan Mastektomi (Inoperable/Pasien Menolak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 34 (Tim Pelayanan Onkologi) 34.3 [IND2027-R34-03]: Dilakukan pemeriksaan imunohistokimia : ER,PR, HER2 dan KI67
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 34, '34.3', 'Tim Pelayanan Onkologi', 'Dilakukan pemeriksaan imunohistokimia : ER,PR, HER2 dan KI67', '(IMP-Unit) Audit Medis Carcinoma Mammae', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah pasien Ca Mammae yang memiliki hasil pemeriksaan IHK lengkap (ER, PR, HER2, dan Ki-67)', 'Jumlah seluruh pasien Ca Mammae baru (atau post-operasi pengangkatan tumor)', 'patient_episode',
  '{"code_2027": "IND2027-R34-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Lengkap (ER, PR, HER2, KI67) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Sampel Jaringan Rusak/Tidak Cukup - Perlu Biopsi Ulang) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Kendala Biaya/Asuransi/Reagen Habis - Faktor Eksternal) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter Lupa Order/Tidak Standar) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 34 (Tim Pelayanan Onkologi) 34.4 [IND2027-R34-04]: Penetapan stadium sesuai dengan c TNM sebelum pengobatan melalui pemeriksaan foto thorax, USG abdomen, dan bone survey/bone scan
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 34, '34.4', 'Tim Pelayanan Onkologi', 'Penetapan stadium sesuai dengan c TNM sebelum pengobatan melalui pemeriksaan foto thorax, USG abdomen, dan bone survey/bone scan', '(IMP-Unit) Audit Medis Carcinoma Mammae', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah rekam medis pasien Ca Mammae yang memuat staging TNM lengkap disertai bukti penunjang (Foto Thorax, USG Abdomen, dan Bone Scan/Survey)', 'Jumlah seluruh pasien Ca Mammae baru', 'patient_episode',
  '{"code_2027": "IND2027-R34-04", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Stadium Tegak dengan Imaging Lengkap (Thorax, USG, Bone Scan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Imaging Tidak Lengkap (Alat Rusak/Sedang Maintenance - Dirujuk) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Imaging Tidak Lengkap (Pasien Hamil - Menghindari Radiasi/Bone Scan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Stadium Tegak tanpa Imaging Lengkap (Hanya pemeriksaan fisik/Klinis saja) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 34 (Tim Pelayanan Onkologi) 34.5 [IND2027-R34-05]: Tercatat follow-up post operasi 3 bulan, 6 bulan dan 1 tahun pertama kecuali belum 3 bulan operasi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 34, '34.5', 'Tim Pelayanan Onkologi', 'Tercatat follow-up post operasi 3 bulan, 6 bulan dan 1 tahun pertama kecuali belum 3 bulan operasi', '(IMP-Unit) Audit Medis Carcinoma Mammae', 'IMP-Unit',
  '%', '>=', 90, '≥ 90%',
  'Jumlah pasien post-op Ca Mammae yang tercatat melakukan kontrol rutin sesuai jadwal (bulan ke-3, 6, atau 12)', 'Jumlah seluruh pasien post-op Ca Mammae yang seharusnya jadwal kontrol pada periode tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R34-05", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tercatat Lengkap Sesuai Jadwal (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Belum Waktunya Follow-up (Post Op < 3 Bulan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Tercatat (Pasien Meninggal Dunia) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Tercatat (Pasien Pindah RS/Lost to Follow Up/Tidak Datang Kontrol) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Datang Kontrol tapi Data Tidak Dicatat Lengkap (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 34 (Tim Pelayanan Onkologi) 34.6 [IND2027-R34-06]: Tidak ada limfedema pada sisi operasi
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 34, '34.6', 'Tim Pelayanan Onkologi', 'Tidak ada limfedema pada sisi operasi', '(IMP-Unit) Audit Medis Carcinoma Mammae', 'IMP-Unit',
  '%', '>=', 95, '≥ 95%',
  'Jumlah pasien post-mastektomi yang tidak mengalami pembengkakan lengan (limfedema) saat kontrol', 'Jumlah seluruh pasien post-mastektomi yang dievaluasi', 'patient_episode',
  '{"code_2027": "IND2027-R34-06", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Tidak Ada Limfedema (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Ada Limfedema (Akibat Diseksi Kelenjar Getah Bening Luas/Radiasi Wajib - Risiko Medis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Ada Limfedema (Pasien tidak patuh latihan paska operasi) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Ada Limfedema (Akibat Teknik Operasi Kurang Baik/Kurang Edukasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 35 (Tim Pencegahan Resistensi Antimikroba) 35.1 [IND2027-R35-01]: Kepatuhan Pemberian Antibiotik Empirik Sistemik Empirik Sesuai Standar
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 35, '35.1', 'Tim Pencegahan Resistensi Antimikroba', 'Kepatuhan Pemberian Antibiotik Empirik Sistemik Empirik Sesuai Standar', '(IMP-RS) Sasaran Keselamatan Pasien', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah pasien yang mendapatkan antibiotik empirik sistemik sesuai standar', 'Jumlah pasien yang direview kesesuaian terapi antibiotik empirik sistemik pada periode pengukuran', 'patient_episode',
  '{"code_2027": "IND2027-R35-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pemberian Sesuai Standar PPK/PPAB (Tepat Jenis, Dosis, Interval, dan Rute Injeksi) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Kriteria Eksklusi (Pasien hanya mendapatkan antibiotik empirik secara oral) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Kriteria Eksklusi (Terapi Definitif: Hasil kultur dan uji kepekaan bakteri sudah terkonfirmasi di awal terapi/pasien rujukan) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Penyimpangan Terjustifikasi (Ada Riwayat Alergi terhadap lini pertama PPAB — terdokumentasi jelas di rekam medis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Penyimpangan Terjustifikasi (Ada Riwayat Kegagalan Terapi lini sebelumnya — terdokumentasi jelas di rekam medis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai Standar (Ketidaktepatan Dosis: Underdose atau Overdose tanpa penyesuaian fungsi ginjal/hati) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai Standar (Ketidaktepatan Interval / Frekuensi pemberian obat harian) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai Standar (Ketidaktepatan Pemilihan Jenis Antibiotik / Overprescribing lini tinggi tanpa indikasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai Standar (Ketidaktepatan Rute/Cara Pemberian) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Sesuai Standar (Pasien dengan diagnosis infeksi ganda, salah satu diagnosis tidak tertangani sesuai PPAB) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 36 (Tim Peningkatan Kinerja Klinis) 36.1 [IND2027-R36-01]: Visitasi Pasien High Risk dan High Cost
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 36, '36.1', 'Tim Peningkatan Kinerja Klinis', 'Visitasi Pasien High Risk dan High Cost', '(IMP-RS) Rencana Strategis Rumah Sakit', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah Pasien High Risk dan High Cost yang Divisite', 'Jumlah Pasien High Risk dan High Cost yang  Seharusnya Divisite', 'patient_episode',
  '{"code_2027": "IND2027-R36-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Dilakukan Visitasi & Asesmen MPP (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Divisit (Pasien Pulang/Rujuk/Meninggal sebelum 1x24 jam atau sebelum sempat divisit) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Divisit (Pasien/Keluarga Menolak pendampingan MPP) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Divisit (Lolos Skrining: Perawat/Dokter ruangan tidak melapor ke MPP) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Divisit (Kelalaian MPP: Sudah dilaporkan tapi tidak ditindaklanjuti) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.1 [IND2027-R37-01]: Kepatuhan Jam Visite Dokter Spesialis
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.1', 'Verlos Kamer', 'Kepatuhan Jam Visite Dokter Spesialis', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '>=', 80, '≥ 80%',
  'Jumlah Pasien yang Divisite Jam 06.00-14.00', 'Jumlah Pasien yang Diamati', 'patient_episode',
  '{"code_2027": "IND2027-R37-01", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Visite Hari Kerja (06.00-14.00) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Visite Hari Kerja (Diatas 14.00) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Visite Hari Libur", "numerator": false, "denominator": false, "eligible": false}, {"code": 3, "label": "Tidak Visite (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": null, "label": "Divisitekan Spesialis Lain", "numerator": false, "denominator": false, "eligible": false}, {"code": null, "label": "Pasien Masih di PONEK/IGD", "numerator": false, "denominator": false, "eligible": false}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.2 [IND2027-R37-02]: Tingkat Validitas Data Asesmen Awal Kebidanan terhadap Kondisi Aktual Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.2', 'Verlos Kamer', 'Tingkat Validitas Data Asesmen Awal Kebidanan terhadap Kondisi Aktual Pasien', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah item asesmen (TTV, Alergi, Risiko Jatuh, Skrining Nyeri) yang terisi AKURAT sesuai kondisi real pasien', 'Jumlah total rekam medis pasien baru yang diaudit pada bidan tersebut', 'patient_episode',
  '{"code_2027": "IND2027-R37-02", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Seluruh Data Pasien Baru Akurat (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Tanda Vital Tidak Sesuai Fisik (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tingkat Kesadaran Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skor Risiko Jatuh Tidak Akurat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Skrining Nyeri Tidak Sesuai (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Riwayat Alergi Tidak Tercatat (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Status Nutrisi/Diet Salah Input (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.3 [IND2027-R37-03]: Kepatuhan Petugas Dalam Melaksanakan Instruksi dan Arahan dari Atasan (Pelayanan Maupun Non-Pelayanan)
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.3', 'Verlos Kamer', 'Kepatuhan Petugas Dalam Melaksanakan Instruksi dan Arahan dari Atasan (Pelayanan Maupun Non-Pelayanan)', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 100, '100%',
  'Jumlah Tindakan/Instruksi dari Atasan yang Telah Dilakukan', 'Jumlah Tindakan/Instruksi yang Harus Dilakukan', 'patient_episode',
  '{"code_2027": "IND2027-R37-03", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": null, "label": "Tidak Terdapat Tugas Tambahan Dari Atasan Pada Pasien Ini", "numerator": false, "denominator": false, "eligible": false}, {"code": 1, "label": "Melaksanakan Instruksi dari Atasan Terhadap Perawatan Pasien Ini (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Melaksanakan Instruksi dari Atasan (Pasien Menolak/Keluarga Menolak) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Melaksanakan Instruksi dari Atasan (Tenaga Medis Tidak Patuh) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.4 [IND2027-R37-04]: Kelengkapan Assessment Pengantar Transfer Pasien dari IGD
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.4', 'Verlos Kamer', 'Kelengkapan Assessment Pengantar Transfer Pasien dari IGD', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah pasien dengan assessment pengantar transfer yang lengkap', 'Jumlah pasien yang ditransfer dari IGD', 'patient_episode',
  '{"code_2027": "IND2027-R37-04", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Formulir Transfer Terisi Lengkap (SBAR, TTV, Terapi, Tindakan) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Situasi Life Saving/Cito - Transfer dipercepat demi keselamatan, admin menyusul) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Lengkap (Gangguan Sistem E-RM/Jaringan - Ada bukti lapor IT) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Lengkap (Dokter/Perawat Lupa mengisi item penting) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Ada Formulir Transfer (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.5 [IND2027-R37-05]: Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.5', 'Verlos Kamer', 'Kekosongan BHP, Linen dan Barang Penunjang Perawatan Pasien Lainnya', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan kendala kekosongan barang penunjang perawatan', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R37-05", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Pasien Dirawat Tanpa Kendala (Code 1)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kekosongan BHP dan Linen (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 3, "label": "Pasien Dirawat Dengan Kendala Penunjang Lainnya (Code 3)", "numerator": true, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.6 [IND2027-R37-06]: Kekosongan Obat Selama Perawatan Pasien
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.6', 'Verlos Kamer', 'Kekosongan Obat Selama Perawatan Pasien', '(IMP-Unit) Lokal Unit Pelayanan', 'IMP-Unit',
  '%', '=', 0, '0%',
  'Jumlah Pasien dengan Kekosongan Obat', 'Jumlah Pasien yang Dirawat', 'patient_episode',
  '{"code_2027": "IND2027-R37-06", "indicator_direction": "negative", "numerator_code": 3, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 3, "label": "Adanya Kekosongan Obat (Code 3)", "numerator": true, "denominator": true, "eligible": true}, {"code": 1, "label": "Tidak Adanya Kekosongan Obat (Code 1)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.7 [IND2027-R37-07]: Angka Kejadian Unplanned Return Ibu Hamil dengan Komplikasi atau Partus Presipitatus
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.7', 'Verlos Kamer', 'Angka Kejadian Unplanned Return Ibu Hamil dengan Komplikasi atau Partus Presipitatus', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 2, '2%',
  'Jumlah pasien ibu hamil yang kembali ke PONEK dalam waktu ≤ 24 jam setelah dipulangkan', 'Jumlah seluruh pasien ibu hamil yang diperiksa di PONEK dan diputuskan untuk dipulangkan', 'patient_episode',
  '{"code_2027": "IND2027-R37-07", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": null, "label": "Pasien Tidak Dipulangkan dan Lanjut Rawat", "numerator": false, "denominator": false, "eligible": false}, {"code": 1, "label": "Tidak Ada Kejadian Return (Pasien aman) (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Terjadi Return (Proses persalinan sangat cepat tak terprediksi/Multipara) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Terjadi Return (Pasien sebelumnya Pulang Paksa/APS menolak rawat) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terjadi Return (Kesalahan Diagnosa Awal: Dipulangkan padahal sudah inpartu/KPD) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Terjadi Return (Gagal mendeteksi komplikasi PEB/Perdarahan saat pemulangan awal) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.8 [IND2027-R37-08]: Kelengkapan Pengisian Partograf pada Fase Aktif
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.8', 'Verlos Kamer', 'Kelengkapan Pengisian Partograf pada Fase Aktif', '(IMP-RS) Pelayanan Klinis Prioritas', 'IMP-RS',
  '%', '=', 100, '100%',
  'Jumlah rekam medis persalinan pervaginam yang partografnya terisi lengkap (Grafik pembukaan, DJJ, Nadi, Kontraksi) sesuai standar WHO', 'Jumlah seluruh persalinan pervaginam yang memasuki fase aktif di VK', 'patient_episode',
  '{"code_2027": "IND2027-R37-08", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": 1, "label": "Partograf Terisi Lengkap (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diisi (Pasien Datang Pembukaan Lengkap/Hampir Lengkap) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diisi (Partus Presipitatus / Lahir Brojol < 1 jam sejak masuk) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Tidak Diisi (Diputuskan SC Cito saat baru masuk fase aktif/Gawat Janin) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Tidak Diisi / Tidak Lengkap (Padahal pasien lama di fase aktif - Kelalaian) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- Room 37 (Verlos Kamer) 37.9 [IND2027-R37-09]: Waktu Tanggap Operasi Sectio Caesarea Emergency
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
) VALUES (
  2027, 37, '37.9', 'Verlos Kamer', 'Waktu Tanggap Operasi Sectio Caesarea Emergency', '(INM) Indikator Nasional Mutu', 'INM',
  '%', '=', 100, '100%',
  'Jumlah Pasien yang Diputuskan Tindakan Seksio Sesarea Emergensi Kategori I (Satu) yang Mendapatkan Tindakan Seksio Sesarea Emergensi <= 30 Menit', 'Jumlah Pasien yang Diputuskan Tindakan Seksio Sesarea Emergensi Kategori I', 'patient_episode',
  '{"code_2027": "IND2027-R37-09", "indicator_direction": "positive", "numerator_code": 1, "measurement_type": "ratio", "response_capture_mode": "categorical"}'::jsonb, '[{"code": null, "label": "Bukan Pasien Sectio Caesarea Emergency", "numerator": false, "denominator": false, "eligible": false}, {"code": 1, "label": "Waktu ≤ 30 Menit (Code 1)", "numerator": true, "denominator": true, "eligible": true}, {"code": 2, "label": "Waktu > 30 Menit (Perlu Stabilisasi Ibu: Kejang/Tensi/Syok sebelum transport) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Waktu > 30 Menit (Menunggu persetujuan keluarga/Informed Consent alot) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 2, "label": "Waktu > 30 Menit (Kamar Operasi Penuh Cito Lain - Antrian Medis) (Code 2)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Waktu > 30 Menit (Keterlambatan Tim Operasi/Anestesi/Transfer Pasien) (Code 3)", "numerator": false, "denominator": true, "eligible": true}, {"code": 3, "label": "Waktu > 30 Menit (Masalah Administrasi/Birokrasi) (Code 3)", "numerator": false, "denominator": true, "eligible": true}]'::jsonb, true, 'published', 1
) ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

-- ============================================================================
-- 4 Unit Retensi Skema 2026 -> 2027 (Room 5 Farmasi, Room 16 PPI, Room 17 MRS, Room 38 Bid Yanmed-Kep)
-- ============================================================================
INSERT INTO aureka_quality.indicator_profiles (
  profile_year, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  schema_json, options_json, is_active, status, version
)
SELECT
  2027, room_id, code, unit_name, title, indicator_type, category,
  unit_of_measure, target_operator, target_value, target_text,
  numerator_definition, denominator_definition, measurement_grain,
  jsonb_set(coalesce(schema_json, '{}'::jsonb), '{retained_from_year}', '2026'::jsonb, true),
  options_json, true, 'published', version
FROM aureka_quality.indicator_profiles
WHERE profile_year = 2026 AND room_id IN (5, 16, 17, 38) AND is_active AND status = 'published'
ON CONFLICT (profile_year, code, version) DO UPDATE SET
  room_id = EXCLUDED.room_id, unit_name = EXCLUDED.unit_name, title = EXCLUDED.title,
  indicator_type = EXCLUDED.indicator_type, category = EXCLUDED.category,
  unit_of_measure = EXCLUDED.unit_of_measure, target_operator = EXCLUDED.target_operator,
  target_value = EXCLUDED.target_value, target_text = EXCLUDED.target_text,
  numerator_definition = EXCLUDED.numerator_definition, denominator_definition = EXCLUDED.denominator_definition,
  measurement_grain = EXCLUDED.measurement_grain, schema_json = EXCLUDED.schema_json,
  options_json = EXCLUDED.options_json, is_active = true, status = 'published', updated_at = now();

COMMIT;
