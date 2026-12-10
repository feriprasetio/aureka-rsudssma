// Temporary synthetic route fixture. No application datasets or legacy code copied.
import {execFileSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
import {writeFileSync} from 'node:fs';

const [source, output] = process.argv.slice(2);
if (!source || !output) throw Error('source and output required');
const expectedSha = '2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311';
const actual = execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim();
if (actual !== expectedSha) throw Error('baseline mismatch');
const {readWorkspaceHash} = await import(pathToFileURL(path.resolve(source,'lib/aureka/workspace-route.ts')).href);
const roots = ['beranda','ringkasan','halaman-utama','analitik-rumah-sakit','analitik','infografis','infographics','analitik-laporan','nara','nara-ai','pasien','register-pasien','indikator-mutu','mutu-klinis','metadata','peningkatan-kinerja-klinis','keselamatan-pasien','manajemen-risiko','sumber-daya-manusia','tenaga-klinis','pendidikan-dan-pelatihan','program','program-indikator','sekretariat','secretariat','pengaturan','administrasi','unknown','__proto__','constructor',''];
const parts = ['','register-pasien','metadata-pasien','database-pasien','tambah-pasien','direktori-pasien','rekapan-pasien','pola-perawatan','analisis-rekam-medis','statistik','stats','realcost','clinical-pathway','audit-kematian','audit-death','audit-klinis','clinical-audit','audit-klinis-dan-kematian','oppe-fppe','audit-indikator','hasil-capaian','monitoring','usulan-indikator','form-logbook','profil-indikator','rekonsiliasi','spm','spo','kinerja-pic','oppe','training','in-house-training','student-orientation','orientasi-mahasiswa','directory','team','fppe','program-kerja','undangan','invitations','kirim-undangan','recommendations','rtl','rtl-dewas','rtl-direktur','rtl-kabid','audit-log','profile','security','users','units','appearance','system','permissions','mydata','legal','incidents','investigation','fmea-reactive','survey','responses','register','mitigation','connections','fmea','fmea-overview','evaluation','unknown','__proto__'];
const details = ['','hasil-capaian','manual','kategori-indikator','kinerja-pic','area-prioritas','usulan-indikator','timeline','tambah-pasien','direktori-pasien','pola-perawatan','icd-10','icd','los','readmisi','visite','pemulangan','case-mix','ringkasan','unknown'];
const hashes = new Set(['','#','#/','#/UNKNOWN','//pasien','#/PASIEN/register-pasien/pola-perawatan/LOS']);
for (const root of roots) {
  hashes.add('#'+root);
  hashes.add('#/'+root.toUpperCase());
  for (const part of parts) {
    for (const detail of details) hashes.add('#'+[root,part,detail].join('/'));
  }
}
for (const tab of details) hashes.add('#pasien/register-pasien/pola-perawatan/'+tab);
const rows = [...hashes].map(hash=>({hash,expected:readWorkspaceHash(hash)}));
writeFileSync(output,JSON.stringify(rows));
console.log('Generated source route cases:', rows.length);
