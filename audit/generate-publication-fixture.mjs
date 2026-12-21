// Synthetic-only fixture, actual baseline publication functions as oracle.
import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const load=p=>import(pathToFileURL(path.resolve(source,p)).href);
const {NATIONAL_INDICATORS:national}=await load('lib/aureka/national-indicators.ts');
const {NATIONAL_INDICATOR_CLUSTERS:groups}=await load('lib/aureka/public-indicator-clusters.ts');
const {nationalCode, safePublicPartition, buildPublicInm}=await load('lib/aureka/public-publication-engine.ts');
const aliases=['kecepatan respon terhadap komplain','kepatuhan jam visite dokter spesialis','kepatuhan upaya pencegahan risiko cedera akibat pasien jatuh','indeks kepuasan pasien','waktu tanggap operasi sectio caesarea emergency','waktu lapor hasil tes kritis laboratorium'];
const titles=[...national.map(x=>x[1]),...aliases,...national.map(x=>' '+x[1].toUpperCase().replaceAll(' ','--')+' '),'unknown',''].map(input=>({input,expected:nationalCode(input)??null}));
const counts=[-1,0,1,4,5,6,10,1.5,9007199254740991,9007199254740992];
const partitions=[[],...counts.map(count=>[{label:'A',count}]),...counts.flatMap(a=>counts.flatMap(b=>['A','B'].map(label=>[{label:'A',count:a},{label,count:b}])) )].map(input=>({input,expected:safePublicPartition(input)}));
const base=()=>national.map(([code,title],i)=>({profile:{code,title,indicator_type:'INM',target_value:80,target_operator:'>='},continuous:i%3===0,unit:'menit',monthly:[{month:1,validatedRecords:1,mean:85,rate:85,numerator:17,denominator:20,observations:20}]}));
const publications=[];
function add(name,input,month=1){
 let expected;try{expected={ok:buildPublicInm(input,2026,month)}}catch(e){expected={error:e.message}}
 publications.push({name,input,month,expected});
}
add('baseline',base());add('invalid month',base(),0);add('invalid month',base(),13);add('empty',[]);add('missing',base().slice(1));add('duplicate',[...base(),base()[0]]);
let unknown=base();unknown[0].profile.title='unmapped';add('unmapped',unknown);
let noData=base();noData.forEach(r=>r.monthly=[]);add('no data',noData);
for(let i=0;i<13;i++){
 for(const n of [0,1,4,5,10]){
  let rows=base();Object.assign(rows[i].monthly[0],{denominator:n,observations:n});add('sample '+i+' '+n,rows);
 }
 for(const operator of ['>=','>','<=','<','=','invalid']){
  let rows=base();Object.assign(rows[i].profile,{target_operator:operator,target_value:85});add('operator '+i+' '+operator,rows);
 }
 for(const target_value of [null,'','80','0x50','0b1010000','oops',false]){
  let rows=base();rows[i].profile.target_value=target_value;add('target '+i+' '+target_value,rows);
 }
 let rows=base();rows[i].monthly[0].validatedRecords=0;add('unvalidated '+i,rows);
 rows=base();rows[i].monthly[0].mean=null;rows[i].monthly[0].rate=null;add('missing value '+i,rows);
 rows=base();rows[i].profile.indicator_type='IMUT';add('not INM '+i,rows);
}
writeFileSync(output,JSON.stringify({titles,partitions,publications,groups,national}));
console.log(JSON.stringify({titles:titles.length,partitions:partitions.length,publications:publications.length}));
