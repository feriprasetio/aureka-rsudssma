import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const load=p=>import(pathToFileURL(path.resolve(source,p)).href);
const {isMaterialWorkbookSourceRow:material}=await load('lib/aureka/quality-import-row-filter.ts');
const {resolveProfileVersions:resolve,compareProfileVersions:compare}=await load('lib/aureka/profile-version-compare.ts');
const {parseClinicalCostLinkage:cost}=await load('lib/aureka/clinical-cost-linkage.ts');
const {parseClinicalEventSummary:event}=await load('lib/aureka/clinical-event-observations.ts');
const {parseClinicalJourney:journey,parseRiskEffectiveness:risk}=await load('lib/aureka/clinical-journey-control.ts');
const workbook=[],versions=[],contracts=[];
const cells=[null,'',' ','#REF!','#VALUE!','#NUM!','#NAME?','#DIV/0!','#N/A','#NULL!','#SPILL!','#CALC!','#ref! ignored',' #VALUE!x ',0,-1,3.25,false,true,'synthetic',{},[]];
for(const a of cells)for(const b of cells){
 const values={a,b,serial:1},fields=['a'],observations=['b'];
 workbook.push({values,fields,observations,expected:material(values,fields,observations)});
}
const base={id:'a',code:'X',room_id:6,profile_year:2026,version:1,title:'Synthetic',target_value:80,schema_json:{measurement_type:'ratio',nested:{a:1,b:2}},options_json:[{label:'A',code:1}]};
for(const key of ['id','code','room_id','profile_year','version','title','target_value','status','schema_json','options_json','is_active']){
 for(const value of [null,'',0,1,2,6,'6',2026,'2026',true,'new',{nested:{b:2,a:1},measurement_type:'ratio'},[{label:'A',code:1}]]){
  const anchor=structuredClone(base),after={...structuredClone(base),id:'b',version:2,[key]:value},rows=[anchor,after];
  versions.push({rows,anchor,after,resolved:resolve(rows,anchor),compared:compare(anchor,after)});
 }
}
const bases={
 cost:{import_id:'synthetic',method:'mrn_normalized_admission_discharge_unique_candidate_v1',episodes:10,minimum_cohort:5,cohort_limit:100,states:[{state:'unique_validated_candidate',count:10}],cohorts:[{template_code:'SYN',inacbg_code:'SYN',class_code:'1',n:5,mean_tarif_rs:10,mean_tariff_inacbg:12,mean_gap:-2,mean_los:4,tarif_n:5,ina_n:5,los_n:5}]},
 event:{year:2026,room_id:6,basis:'reviewed_actual_event_observations_v1',named_allowed:true,kinds:[{kind:'visite',n:10,mean_minutes:null,median_minutes:null},{kind:'laboratory',n:5,mean_minutes:30,median_minutes:28}],doctors:[{staff_id:'synthetic',name:'Synthetic',n:5,morning:3,after_14:1,before_06:1}]},
 journey:{year:2026,room_id:6,basis:'source_coverage_not_patient_sequence_v1',stages:['igd','ekg','lab','radiology','intervention','pharmacy','transfer','visite','outcome'].map((stage,i)=>({stage,ord:i+1,label:stage,profiles:2,observations:10,source_records:5,approved_observations:5,linked_local_episodes:5,non_episode_observations:5})),consultation:{n:5,linked:4,timed:3},pathway:{n:6,validated:5,source_linked:5,episode_linked:4},clinical_review:{n:5,validated:5,source_linked:4},stemi_candidates:{n:3,validated:2,local_episodes:2},local_closed_episodes:5,record_count:10},
 risk:{risk_id:'synthetic',basis:'linked_evaluation_evidence_v1',baseline:12,residual:5,plans:[{id:'p',plan_code:'P',status:'active',target_likelihood:2,target_impact:3}],fmea_count:1,action_count:1,evaluated_count:1,effective_count:1,actions:[{id:'a',title:'Synthetic',status:'done',due_date:null,improvement_method:'PDSA',result:'efektif',decision:'ditutup',evaluated_at:'2026-01-01',sources:[{kind:'risk',id:'synthetic'}]}]}
};
const parsers={cost:v=>cost(v,'synthetic'),event:v=>event(v,2026,6),journey:v=>journey(v,2026,6),risk:v=>risk(v,'synthetic')};
function add(kind,input){let expected;try{parsers[kind](input);expected=true}catch{expected=false}contracts.push({kind,input,expected});}
for(const [kind,base] of Object.entries(bases)){
 add(kind,base);
 for(const key of Object.keys(base))for(const value of [null,-1,0,1,5,10,100,1.5,'wrong',[],{}]){
  add(kind,{...base,[key]:value});
 }
 for(const [key,value] of Object.entries(base)){
  const nested=Array.isArray(value)?value[0]:value;
  if(!nested||typeof nested!=='object')continue;
  for(const sub of Object.keys(nested))for(const replacement of [null,-1,0,1,5,100,'wrong']){
   const row=structuredClone(base);
   if(Array.isArray(value))row[key][0][sub]=replacement;else row[key][sub]=replacement;
   add(kind,row);
  }
 }
}
writeFileSync(output,JSON.stringify({workbook,versions,contracts}));
console.log('Integration fixtures:',workbook.length,versions.length,contracts.length);
