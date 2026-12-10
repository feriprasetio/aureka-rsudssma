// Synthetic inputs only; expected results from actual pinned source.
import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output] = process.argv.slice(2);
if (!source || !output) throw Error('source and output required');
if (execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311') throw Error('baseline mismatch');
const load=p=>import(pathToFileURL(path.resolve(source,p)).href);
const {calculateClinicalPathwayMetrics:cp}=await load('lib/aureka/clinical-pathway-metrics.ts');
const {gradeIncident:grade}=await load('lib/patient-safety/grading.ts');
const {parsePatientRecordAnalytics:parse,patientRecordCoverage:coverageFn}=await load('lib/aureka/patient-record-analytics.ts');
const services=['compliant','non_compliant','pending','excluded'].flatMap(status=>[false,true].map(exclusionValidated=>({status,exclusionValidated})));
const components=['complete','incomplete','pending','not_applicable'].flatMap(status=>Array.from({length:16},(_,mask)=>({status,required:!!(mask&1),validated:!!(mask&2),clinicallyExcluded:!!(mask&4),exclusionValidated:!!(mask&8)})));
const episodes=['eligible','excluded','pending'].flatMap(eligibility=>['compliant','non_compliant','pending'].map(compliance=>({eligibility,compliance})));
const inputs=[{},...services.map(x=>({ppaServiceObservations:[x]})),...components.map(x=>({requiredComponents:[x]})),...episodes.map(x=>({patientEpisodes:[x]})),...Array.from({length:120},(_,i)=>({ppaServiceObservations:Array.from({length:i},(_,j)=>services[(i+j*3)%services.length]),requiredComponents:Array.from({length:i},(_,j)=>components[(i*7+j)%components.length]),patientEpisodes:Array.from({length:i},(_,j)=>episodes[(i+j*5)%episodes.length])}))];
const pathway=inputs.map(input=>({input,expected:cp(input)}));
const likelihood=['','unknown','sangat jarang','jarang','mungkin','sering','sangat sering','  SANGAT JARANG (1)  '];
const impacts=['','unknown','tidak signifikan','minor','moderat','mayor','katastropik','  MODERAT (3)  '];
const grading=likelihood.flatMap(D4=>impacts.flatMap(D7=>['','Sentinel','KTD'].map(A7=>({A7,D4,D7})))).map(input=>({input,expected:grade(input)}));
const countKeys=['episodes','unique_patients','inpatient_episodes','discharged_inpatients','active_inpatients','valid_mrn','invalid_mrn','diagnosis_available','diagnosis_missing','icd10_coded','diagnosis_uncoded','los_count'];
const base={allowed:true,year:2026,scope_room_id:7,...Object.fromEntries(countKeys.map(k=>[k,0])),average_los:null,monthly:Array.from({length:12},(_,i)=>({month:i+1,count:0})),top_icd10:[],los_bands:[],units:[]};
const variants=[base,{...base,allowed:false},{...base,allowed:1},{...base,year:2025},{...base,scope_room_id:null},{...base,scope_room_id:8},{...base,monthly:base.monthly.slice(1)},{...base,monthly:[...base.monthly.slice(1),base.monthly[1]]},{...base,average_los:0},{...base,los_count:1},{...base,los_count:1,discharged_inpatients:1,average_los:2.5},{...base,los_count:2,discharged_inpatients:1,average_los:2.5},{...base,top_icd10:[{code:'TEST',diagnosis:'Synthetic',count:1}]},{...base,top_icd10:[{code:'TEST',count:1}]},{...base,los_bands:[{label:'Synthetic',count:-1}]},{...base,units:[{unit:'Synthetic',episodes:1,inpatient:1,active:0,los_count:1,average_los:2.5}]},...countKeys.flatMap(k=>[{...base,[k]:-1},{...base,[k]:1.5},{...base,[k]:9007199254740992}]),Object.fromEntries(Object.entries(base).filter(([k])=>k!=='average_los')),null,[]];
const analytics=variants.map(input=>{
 let expected='ok';
 try {parse(input,{roomId:7,year:2026});} catch(e) {expected=e.message.startsWith('Tidak ada akses')?'denied':e.message.startsWith('Ringkasan LOS')?'los':'invalid';}
 return {input,year:2026,room_id:7,expected};
});
const numbers=[-1,0,0.5,1,2,3,4,7,100,9007199254740991,9007199254740992];
const coverage=numbers.flatMap(observed=>numbers.map(eligible=>({observed,eligible,expected:coverageFn(observed,eligible)})));
writeFileSync(output,JSON.stringify({pathway,grading,analytics,coverage}));
console.log(JSON.stringify({pathway:pathway.length,grading:grading.length,analytics:analytics.length,coverage:coverage.length}));
