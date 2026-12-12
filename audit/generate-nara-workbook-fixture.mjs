import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const load=p=>import(pathToFileURL(path.resolve(source,p)).href);
const {readNaraTables,naraVisualTable}=await load('lib/nara-artifacts.ts');
const {parseNaraVisual}=await load('lib/nara-visual.ts');
const {classifyQualityWorkbookName,isStandardUnitWorkbook,inspectQualityWorkbookRouting}=await load('lib/aureka/quality-workbook-source-audit.ts');
const tables=[],visuals=[],workbooks=[];
for(const sep of ['\n','\r\n'])for(const pre of ['', 'Ringkasan', '~~~', '```'])for(const head of ['| A | B |','A | B','| A | B | C |'])for(const divider of ['| --- | --- |','| :--- | ---: |','| -- | --- |','| --- | --- | --- |'])for(const body of ['| x | 1 |','x | 1','| a\\|b | 2 |','| x | y | z |','']){
 const input=[pre,head,divider,body,'Catatan'].join(sep);tables.push({input,expected:readNaraTables(input)});
}
function visual(v){const input='Ringkasan [[NARA_VISUAL]]'+JSON.stringify(v)+'[[/NARA_VISUAL]] Catatan',expected=parseNaraVisual(input);visuals.push({input,expected,table:expected.visual?naraVisualTable(expected.visual):null});}
for(const chartType of ['bar','line','pie','heatmap','risk_matrix','invalid'])for(const title of ['Contoh','',null])for(const count of [-1,0,5,'disembunyikan',null])for(const series of [[],[{dataKey:'value',label:'Nilai'}],[{dataKey:'unsafe<script',label:'x'}]]){
 visual({title,chartType,series,data:[{label:'A',y:'B',value:count,likelihood:2,impact:3,count}]});
}
const names=["Indikator Mutu Tahunan","Informasi dan Pengaduan","Informatika dan Teknologi","Instalasi Ambulance","Instalasi Bedah Sentral","Instalasi Farmasi","Instalasi Gawat Darurat","Instalasi Gizi","Instalasi Hemodialisis","Instalasi Laboratorium","Instalasi Radiologi","Instalasi Rawat Jalan","Instalasi Rehab Medik","Instalasi Rekam Medis","Tim Koordinasi Pendidikan","Neonatal Intensive Care Unit","Intensive Care Unit","Nifas Obstetrics & Gynecology","Perinatology & Neonatology","Promosi Kesehatan Rumah Sakit","Rawat Inap Anak","Rawat Inap Bedah","Rawat Inap Isolasi","Rawat Inap Penyakit Dalam","Rawat Inap Saraf","Rawat Inap VIP","Tim Investigasi","Tim Pelayanan Human Immunodeficiency Virus","Tim Pelayanan Keluarga Berencana Rumah Sakit","Tim Pelayanan Obstetri Neonatal Emergensi Komprehensif","Tim Pelayanan Onkologi","Verlos Kamer","unknown","Neonatal Intensive Care Unit","Instalasi Gawat Darurat","Instalasi Farmasi"];
for(const n of names)for(const suffix of [' 2026.xlsx','.XLSX','.csv'])for(const sheets of [[],['Logbook','Profil'],['Copy Resep Rajal','Copy Resep Ranap']]){
 const name=n+suffix,hint=classifyQualityWorkbookName(name),room=hint?.roomId??1;workbooks.push({name,sheets,room,hint,standard:isStandardUnitWorkbook(hint,room,sheets)});
}
const logbookRouting=[];
for(const prefix of ['Instalasi Gawat Darurat','Instalasi Farmasi','Instalasi Rawat Jalan','Indikator Mutu Tahunan','Contoh']) {
 for(const suffix of [' 2025.xlsx',' 2026–2025.XLSX',' 12025 20260.xlsx',' 2027.xlsx','.xlsx']) {
  for(const room of [5,6,9,11]) for(const year of [2026,2027]) {
   const name=prefix+suffix;
   // Special-format redirect depends on the chosen legacy uploader and is out of scope.
   const blockers=inspectQualityWorkbookRouting(name,room,year).blockers.flatMap(message=>{
    const y=/^Tahun pada nama workbook \((\d+)\)/.exec(message);
    if(y)return [['year',Number(y[1])]];
    if(message.startsWith('Workbook tahunan adalah referensi master indikator'))return [['master']];
    const r=/^Workbook teridentifikasi untuk (.+) \(unit (\d+)\),/.exec(message);
    if(r)return [['room',Number(r[2]),r[1]]];
    if(message.startsWith('Workbook Farmasi memakai beberapa sheet')||message.startsWith('Workbook Rawat Jalan menggunakan matriks'))return [];
    throw Error('Unexpected source blocker: '+message);
   });
   logbookRouting.push({name,room,year,blockers});
  }
 }
}
writeFileSync(output,JSON.stringify({tables,visuals,workbooks,logbookRouting}));
console.log('NARA/workbook fixtures:',tables.length,visuals.length,workbooks.length,logbookRouting.length);
