// Differential tests for changed catalog entries only. Keep historical fixtures separate.
import {readFileSync,writeFileSync,existsSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
const [src,cache]=process.argv.slice(2);
const read=f=>readFileSync(f,'utf8');
const sha=x=>createHash('sha256').update(x).digest('hex');
const git=(...args)=>execFileSync('git',args,{cwd:src,encoding:'utf8'}).trim();
const pin='d25b6a335add22456e0f4bfc931d59f083d61952';
const index=JSON.parse(read(resolve(cache,'index.json')));
assert.equal(index.pin,pin);
assert.equal(git('rev-parse','HEAD'),pin);
assert.equal(git('status','--porcelain','--untracked-files=no'),'');
const output=resolve(cache,'revised-forms.json');
const rev=read(resolve(cache,'revisions.json'));
assert.equal(sha(rev),read(resolve(cache,'revisions.json.sha256')).split(' ')[1]);
const key=sha(JSON.stringify([pin,index.cacheKey,sha(rev),sha(read(new URL(import.meta.url)))]));
if(existsSync(output)&&existsSync(output+'.sha256')&&read(output+'.sha256')===key+' '+sha(read(output))){
 console.log('revised form cache hit');process.exit(0);
}
const [engine,dd,coverage,results]=await Promise.all(['indicator-engine','indicator-dropdown','quality-logbook-coverage','quality-results-engine'].map(n=>import(pathToFileURL(resolve(src,'lib/aureka/'+n+'.ts')))));
const lines=read(resolve(src,'components/QualityIndicatorWorkspace.tsx')).split('\n');
const slice=(a,b)=>lines.slice(a-1,b).join('\n');
const pure=[slice(253,254),slice(256,290),slice(386,389),
 'function generic(p,r,choices){const kindNow=kind(p),categoricalCapture=isCategoricalResponseCapture(p)&&!usesStoredAggregateResponse(p,r);'+slice(1279,1280)+';return genericOptions}'].join('\n');
const env={...engine,...dd,...coverage};
const ui=Function(...Object.keys(env),stripTypeScriptTypes(pure)+'\nreturn {empty,responseComplete,generic}')(...Object.values(env));
const cases=[];
const {dx}=JSON.parse(read(resolve(cache,'other.json')));
const old=JSON.parse(read(resolve(cache,'profiles.json')));
for (const patch of JSON.parse(rev).changes) {
 const prev=old.find(c=>c.profile.code===patch.code);
 const profile={...prev.profile,...patch};
 const options=dd.buildIndicatorDropdownOptions(profile,prev.labels);
 const inputs=prev.answers.map(a=>a.r);
 for(const o of options){
   const r={answer:o.answer,code:o.code,source_option:o.source_only,source_label:o.source_label,review_required:o.review_required};
   if(!inputs.some(v=>JSON.stringify(v)===JSON.stringify(r)))inputs.push(r);
 }
 if(profile.schema_json.input_mode==='free_text_event')inputs.push({code:1},{code:3,free_text:''},{code:3,free_text:'synthetic'});
 const rows=inputs.map((r,i)=>({id:'synthetic-'+i,room_id:profile.room_id,status:i%2?'validated':'ready',record_date:'2026-02-28',core_data:{indicator_values:{[profile.code]:r}}}));
 const expected=[false,true].map(include=>{
   const {profile:unused,latestInputAt,monthlyMeanRate,...value}=results.calculateIndicatorResult(profile,rows,2026,include);
   return value;
 });
 const individual=rows.map(row=>{
   const r=results.calculateIndicatorResult(profile,[row],2026,true);
   return [r.annualNumerator,r.annualDenominator,r.annualRate,r.observations,r.targetMet];
 });
 cases.push({profile,kind:engine.resolveMeasurementKind(profile),target:engine.readTarget(profile),
   dropdown:dd.shouldUseIndicatorDropdown(profile),initial:ui.empty(profile),labels:prev.labels,options,
   eligibility:dx.map(d=>coverage.isIndicatorApplicableToDiagnosis(profile.indicator_type,d)),
   answers:inputs.map(r=>({r,complete:ui.responseComplete(profile,r),generic:ui.generic(profile,r,options),select:dd.findIndicatorDropdownSelection(options,r)})),
   rows,expected,individual});
}
writeFileSync(output,JSON.stringify(cases),{mode:0o600});
writeFileSync(output+'.sha256',key+' '+sha(read(output)),{mode:0o600});
console.log(cases.length,cases.flatMap(x=>x.answers).length,cases.flatMap(x=>x.options).length);
