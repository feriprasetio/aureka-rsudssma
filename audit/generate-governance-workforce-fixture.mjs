import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const load=p=>import(pathToFileURL(path.resolve(source,'lib/aureka',p)).href);
const g=await load('governance-review.ts'),o=await load('oppe-engine.ts'),w=await load('training-detail-scope.ts'),i=await load('improvement-source-engine.ts'),e=await load('approved-encounter-analytics.ts'),t=await load('incident-improvement-trace.ts'),r=await load('visible-risk-relations.ts');
const governance=[],oppe=[],contracts=[],relations=[];
const action={recommendation_id:'r',status:'terbuka',due_date:'2026-11-01',improvement_method:'PDSA',cycle_plan:'p',cycle_do:'d',cycle_study_check:'s',cycle_act:'a'};
for(const status of ['terbuka','berjalan','selesai','terverifikasi','dibatalkan','unknown'])for(const due_date of [null,'','2026-12-10','2026-12-11','2026-11-01','bad'])for(const recommendation_id of [null,'r','other'])for(const method of ['PDSA','PDCA','other']){
 const rows=[action,{...action,status,due_date,recommendation_id,improvement_method:method,cycle_do:method==='PDCA'?'':'d'}],visible=['r'];
 governance.push({rows,visible,expected:g.governanceReview(rows,'2026-12-10'),scoped:g.scopedGovernanceActions(rows,visible)});
}
const statuses=['pending','good','needs_review','na','insufficient_data'];
for(const quarter of [1,4])for(const a of statuses)for(const b of statuses)for(const status of ['meets_target','below_target','insufficient_data','manual_review','not_applicable'])for(const targetMet of [null,true,false])for(const criticality of ['standard','critical','high']){
 const behavior=[{id:'meetings_annual',status:a},{id:'b',status:b}],professionalism=[{id:'p',status:a}],clinical=[{profileId:'p',code:'SYN',title:'Synthetic',reason:'Synthetic',status,targetMet,criticality}];
 oppe.push({quarter,behavior,professionalism,clinical,expected:o.buildOppeScore({quarter,behavior,professionalism,clinical})});
}
const u='00000000-0000-4000-8000-000000000001',u2='00000000-0000-4000-8000-000000000002';
const sourceRow={source_id:u,label:'Synthetic',source_status:null,room_id:6};
const base={
 training:{participants:[{id:'participant',event_id:'event'}],certificates:[{id:'cert',participant_id:'participant',event_id:'event',revoked_at:null}]},
 training_snapshot:{kind:'in_house_training',event_id:'event',participant_id:'participant',layout:{},data:{event:{id:'event'},participant:{id:'participant',event_id:'event'}}},
 orientation:{kind:'student_orientation',event_id:'event',participant_id:'participant',layout:{},data:{saved:{id:'participant',event_id:'event'},name:'Synthetic'}},
 education:{staff_id:'staff',rows:[{participant_id:u,event_id:u2,title:'Synthetic',event_type:'course',participant_status:'present',start_at:null,present_sessions:2,recorded_sessions:3,valid_certificates:1}]},
 encounter:{year:2026,room_id:6,as_of:'2026-12-10',basis:'approved_encounter_discharge_year_v1',encounters:10,source_records:11,same_day:1,one_to_three:4,four_to_seven:3,eight_plus:2,mature_30d:7,overlap_or_same_day:2,eligible_observed_30d:6,repeat_observed_30d:1,los_mean_days:3,los_median_days:2},
 trace:{incident_id:'incident',basis:'explicit_incident_improvement_trace_v1',status:'closed',investigations:2,investigations_closed:1,reactive_fmea:2,risks:1,mitigation_plans:1,actions:3,actions_evaluated:2,actions_verified_effective:1,similar_reports:{window_days:90,observed_days:90,window_complete:true,similar_reports:1}},
 sources:[sourceRow],links:[{...sourceRow,source_kind:'risk',linked_at:'2026-01-01'}]
};
const parse={training:v=>w.validateTrainingDetail('event',v.participants,v.certificates),training_snapshot:v=>w.matchesTrainingSnapshot(v,'event','participant'),orientation:v=>w.matchesOrientationSnapshot(v,'event','participant'),education:v=>!!i.parseStaffEducation(v,'staff'),encounter:v=>!!e.parseApprovedEncounterAnalytics(v,2026,6),trace:v=>!!t.parseIncidentImprovementTrace(v,'incident'),sources:v=>!!i.parseImprovementSources(v),links:v=>!!i.parseImprovementLinks(v)};
function add(kind,input){let expected;try{expected=parse[kind](input)===true}catch{expected=false}contracts.push({kind,input,expected});}
for(const [kind,v] of Object.entries(base)){
 add(kind,v);
 for(const value of [null,[],{},-1,'wrong'])add(kind,value);
 if(Array.isArray(v)){
  add(kind,[...v,...v]);
  for(const key of Object.keys(v[0]))for(const value of [null,'',-1,0,1,6,100,'wrong',true])add(kind,[{...v[0],[key]:value}]);
 }else{
  for(const key of Object.keys(v))for(const value of [null,'',-1,0,1,6,100,'wrong',true])add(kind,{...v,[key]:value});
  for(const [key,value] of Object.entries(v)){
   const child=Array.isArray(value)?value[0]:value;
   if(!child||typeof child!=='object')continue;
   for(const sub of Object.keys(child))for(const replacement of [null,'',-1,0,1,90,'wrong',true]){
    const c=structuredClone(v);(Array.isArray(value)?c[key][0]:c[key])[sub]=replacement;add(kind,c);
   }
  }
 }
}
const rows=[{id:'a'},{id:'b'},{id:'c'}],edges=['a','b','c','hidden'].flatMap(source_risk_id=>['a','b','c','hidden'].map(target_risk_id=>({id:source_risk_id+target_risk_id,source_risk_id,target_risk_id,relationship_type:'linked',created_at:'2026-01-01'})));
for(let mask=0;mask<8;mask++)for(const id of ['a','b','c','hidden']){
 const visible=rows.filter((_,i)=>mask&(1<<i));relations.push({rows:visible,edges,id,expected:r.resolveVisibleRiskRelations(visible,edges,id)});
}
writeFileSync(output,JSON.stringify({governance,oppe,contracts,relations}));console.log('Governance fixtures:',governance.length,oppe.length,contracts.length,relations.length);
