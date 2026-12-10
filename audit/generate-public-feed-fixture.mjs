// Actual pinned source feed functions, synthetic rows only.
import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const load=p=>import(pathToFileURL(path.resolve(source,p)).href);
const {publicAggregate,publicInm,closedCandidatePeriods}=await load('supabase/functions/aureka-public-dashboard/public-feed.ts');
const {NATIONAL_INDICATORS:national}=await load('lib/aureka/national-indicators.ts');
const aggregates=[];
for(const domain of ['safety','risk']){
 const period=domain==='safety'?'2026':'Posisi 2026-12-10 / tren 2026';
 const keys=domain==='safety'?{classifications:['KTD','KNC'],actions:['Terbuka','Ditutup'],monthly:['2026-01','2026-12']}:{levels:['Rendah','Tinggi'],controls:['Terkendali/diterima','Belum terkendali'],monthly:['2026-01','2026-12']};
 const inputs=[null,{}, {period:'bad',payload:{}},{period,payload:{unknown:[]}}];
 for(const [key,[a,b]] of Object.entries(keys))for(const n of [-1,0,1,4,5,10,1.5])for(const m of [0,4,5,100]){
  inputs.push({period,payload:{[key]:[{label:a,count:n,private:'synthetic'},{label:b,count:m}]}});
  inputs.push({period,payload:{[key]:[{label:a,count:n},{label:'private label',count:m}]}});
 }
 for(const input of inputs)aggregates.push({domain,input,expected:publicAggregate(input,domain)});
}
const base=()=>national.map(([code,title],i)=>({profile:{code:'SYNTHETIC_'+code,title,indicator_type:'INM',target_value:80,target_operator:'>='},continuous:i%3===0,unit:'menit',monthly:Array.from({length:12},(_,j)=>({month:j+1,validatedRecords:1,mean:80+j,rate:80+j,numerator:16,denominator:20,observations:20}))}));
const inm=[];
function add(name,input,month){let expected;try{expected={ok:publicInm(input,2026,month)}}catch(e){expected={error:e.message}}inm.push({name,input,month,expected});}
for(let month=1;month<=12;month++){
 add('all '+month,base(),month);
 for(let i=0;i<13;i++){
  let rows=base();rows[i].monthly[month-1].validatedRecords=0;add('unvalidated '+i+' '+month,rows,month);
  rows=base();rows[i].monthly[month-1].denominator=4;rows[i].monthly[month-1].observations=4;add('small '+i+' '+month,rows,month);
 }
}
add('missing',base().slice(1),12);add('invalid month',base(),0);
const periods=[];
for(const now of ['2026-11-30T16:59:59Z','2026-11-30T17:00:00Z','2026-12-31T17:00:00Z']){
 const date=new Date(now),current=new Intl.DateTimeFormat('sv-SE',{timeZone:'Asia/Pontianak',year:'numeric',month:'2-digit'}).format(date);
 for(const input of [[],null,['2026-10','2026-11','2026-12'],['2026-11','2026-11'],['2027-01'],['2026-13'],['bad'],['2026-01','2026-02','2026-03','2026-04']]){
  let expected;try{expected={ok:closedCandidatePeriods(input,date)}}catch{expected={error:true}}periods.push({input,current,expected});
 }
}
writeFileSync(output,JSON.stringify({aggregates,inm,periods}));
console.log(JSON.stringify({aggregates:aggregates.length,inm:inm.length,periods:periods.length}));
