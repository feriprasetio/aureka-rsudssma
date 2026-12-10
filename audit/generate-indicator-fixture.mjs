import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const load=p=>import(pathToFileURL(path.resolve(source,p)).href);
const e=await load('lib/aureka/indicator-engine.ts');
const {monthlyQualityCoverage}=await load('lib/aureka/monthly-quality-coverage.ts');
const metadata=[],coverage=[];
const profiles=[
 ...['ratio','proportion','percentage','visit_window','door_to_decision','duration','numeric','occurrence','compliance','unknown'].flatMap(measurement_type=>[
  {schema_json:{measurement_type},target_text:'>= 80%'},{schema_json:{measurement_type,observation_target_value:'1,3',observation_target_operator:'≥'},target_text:'100%'},{schema_json:{measurement_type,result_aggregation:'attainment_percentage'},target_value:100}
 ]),
 ...['target belum ditetapkan pada sumber 2026','standar sumber 0%','80%','≥ 80','<= 30 menit','1,3','-1.5','',null].flatMap(target_text=>['','>=','≤','=',null].map(target_operator=>({target_text,target_operator}))),
 ...['jam visite dokter spesialis','door-to-decision','waktu tanggap','Kt/V','kejadian jatuh','angka kematian','overcrowding','other'].map(title=>({title})),
 {measurement_grain:'daily_metric',numerator_definition:'n',denominator_definition:'d'},
 {target_value:'90%'},
 {target_text:'22:00 sampai 06:00'},
 {target_text:'08.00 – 12.00'},
 {schema_json:{target_start_time:'7:00',target_end_time:'13:30'}},
 {target_text:'25:00 to 03:00'},
 {schema_json:{target_value:12,target_operator:'>'}},
 {target_text:'100%',schema_json:{measurement_type:'numeric',observation_target_value:'',observation_target_operator:'>='}},
];
for(const profile of profiles)for(const actual of [null,-1,0,1.3,30,79.9999999995,80,100])for(const time of ['02:00','08.00','12:00','22:00','bad']){
 metadata.push({profile,actual,time,expected:{kind:e.resolveMeasurementKind(profile),target:e.readTarget(profile),compare:e.compareToTarget(profile,actual),attainment:e.usesContinuousAttainmentTarget(profile),observation:e.compareContinuousObservation(profile,actual),window:e.readVisitWindow(profile),within:e.isWithinVisitWindow(profile,time)}});
}
for(let n=0;n<=12;n++)for(let month=0;month<=13;month++){
 const results=Array.from({length:n},(_,i)=>({continuous:i%2===0,monthly:Array.from({length:i%4===0?0:12},(_,j)=>({month:j+1,observations:(i+j)%3,validatedRecords:i%3,mean:i%4===0?null:5,rate:i%3===0?null:80}))}));
 coverage.push({results,month,expected:monthlyQualityCoverage(results,month)});
}
writeFileSync(output,JSON.stringify({metadata,coverage}));
console.log('Indicator fixture:',metadata.length,coverage.length);
