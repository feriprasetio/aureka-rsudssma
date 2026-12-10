// Synthetic-only differential fixtures; no patient data or legacy runtime copied.
import {execFileSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';

const [source, output, wasmPath] = process.argv.slice(2);
if (!source || !output || !wasmPath) throw Error('source, output and original WASM required');
const baseline = '2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311';
if (execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim() !== baseline) throw Error('baseline mismatch');
const load = name=>import(pathToFileURL(path.resolve(source,'lib/aureka',name)).href);
const {REALCOST_COST_COMPONENTS:components,reconcileRealcostEpisodes} = await load('realcost-engine.ts');
const {previewLogbookEvidence} = await load('bulk-validation.ts');
const {jsObservationSum} = await load('wasm-observation-sum.ts');
if (components.length!==18) throw Error('unexpected source component count');
const {instance} = await WebAssembly.instantiate(readFileSync(wasmPath));
const e = instance.exports;
function wasmSpm(input) {
  const len=input.length*72;
  const ptr=e.alloc_f64(len);
  if (!ptr) throw Error('source allocation failed');
  try {
    new Float64Array(e.memory.buffer,ptr,len).set(input.flat());
    if (e.rollup_spm(ptr,len)!==1) throw Error('source rollup failed');
    return Array.from(new Float64Array(e.memory.buffer,ptr,72));
  } finally { e.free_f64(ptr,len); }
}
const sums=[[],[1e16,1,-1e16],[0],[-0],[1.25,2.5,-0.5],...Array.from({length:20},(_,i)=>Array.from({length:i*137},(_,j)=>(j%29-14)*0.125))].map(input=>({input,expected:jsObservationSum(input)}));
const spm=[1,2,3,12,38,189].map(n=>{
  const input=Array.from({length:n},(_,i)=>Array.from({length:72},(_,j)=>((i*7+j*3)%19-9)*0.125));
  return {input,expected:wasmSpm(input)};
});
function realcostRow(i) {
  const costs=components.map((_,j)=>(i+j*3)%17*0.125);
  const has=i%4!==0;
  const billing=costs.map((v,j)=>has&&((i+j)%7!==0)?v+((i+j)%11===0?1.125:(i+j)%3===0?1:0):null);
  const hospital=costs.reduce((a,b)=>a+b,0)+(i%5===0?1.125:i%3===0?1:0);
  const total=i%7===0?null:hospital+(i%5===0?1.125:0);
  const input={tarif_rs:hospital,tariff_inacbg:10,total_tarif:i%2===0?11:12.125,tarif_poli_eks:1,billing_group_total_tarif_rs:total,has_billing_group:has,costs,billing};
  const source={tarif_rs:hospital,tariff_inacbg:10,total_tarif:input.total_tarif,tarif_poli_eks:1,billing_group_total_tarif_rs:total,cost_components:Object.fromEntries(components.map((x,j)=>[x.key,costs[j]])),billing_group:has?Object.fromEntries(components.flatMap((x,j)=>billing[j]===null?[]:[[x.billingKey,billing[j]]])):{}};
  // The source regards any present key as billing evidence.
  if (Object.keys(source.billing_group).length===0) input.has_billing_group=false;
  return {input,source};
}
const realcost=[0,1,2,37,1000,4096].map(n=>{
  const rows=Array.from({length:n},(_,i)=>realcostRow(i));
  return {input:rows.map(x=>x.input),expected:reconcileRealcostEpisodes(rows.map(x=>x.source))};
});
const ready={status:'ready',archived:false,review_required:false,has_record_date:true,active_room:true,response_pending:false,profile_mismatch:false,source_warning:false,has_response_evidence:true,verified_provider_day:false};
const facts=[];
for (const status of ['archived','validated','ready','draft','unknown']) {
  for (const review_required of [null,false,true]) {
    for (let mask=0;mask<256;mask++) {
      const keys=['archived','has_record_date','active_room','response_pending','profile_mismatch','source_warning','has_response_evidence','verified_provider_day'];
      const row={...ready,status,review_required};
      keys.forEach((key,i)=>row[key]=Boolean(mask&(1<<i)));
      facts.push(row);
    }
  }
}
const logbook=[0,1,32,257,1000,facts.length].map((n,i)=>{
  const input={year:2026,room_id:i%2===0?null:2,records:facts.slice(0,n)};
  return {input,expected:previewLogbookEvidence(input)};
});
writeFileSync(output,JSON.stringify({sums,spm,realcost,logbook}));
console.log(JSON.stringify({sum_cases:sums.length,spm_cases:spm.length,realcost_cases:realcost.length,realcost_rows:realcost.reduce((n,c)=>n+c.input.length,0),logbook_cases:logbook.length,logbook_rows:logbook.reduce((n,c)=>n+c.input.records.length,0)}));
