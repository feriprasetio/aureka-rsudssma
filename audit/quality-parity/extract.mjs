// Node 24. Private cache OUTSIDE the checkout. No production connections or patient records.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, mkdirSync, existsSync, realpathSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';
const here=dirname(fileURLToPath(import.meta.url));
const [src,out]=process.argv.slice(2);
const pin='d25b6a335add22456e0f4bfc931d59f083d61952';
const git=(...args)=>execFileSync('git',args,{cwd:src,encoding:'utf8'}).trim();
assert.equal(git('rev-parse','HEAD'),pin);
assert.equal(git('status','--porcelain','--untracked-files=no'),'');
mkdirSync(out,{recursive:true,mode:0o700});
assert(!realpathSync(out).startsWith(resolve(here,'../..')));
const sha=x=>createHash('sha256').update(x).digest('hex');
const put=(path,val)=>writeFileSync(path,JSON.stringify(val)+'\n',{mode:0o600});
const read=path=>readFileSync(path,'utf8');
const tree=new Map(git('ls-tree','-r',pin).split('\n').map(l=>[l.split('\t')[1],l.split('\t')[0].split(' ')[2]]));
const workspace='components/QualityIndicatorWorkspace.tsx';
const layout='data/quality-audit-layout-2026.json';
const aliases='data/quality-audit-profile-aliases-2026.json';
const modules=['indicator-engine','indicator-dropdown','quality-logbook-coverage','quality-results-engine','outpatient-logbook','pharmacy-logbook'].map(n=>'lib/aureka/'+n+'.ts');
const chunks=[...tree.keys()].filter(p=>/^data\/quality-profile-2026\/chunk-\d+\.json$/.test(p));
const deps=Object.fromEntries([workspace,layout,aliases,...modules,...chunks].map(p=>[p,tree.get(p)]));
const cacheKey=sha(JSON.stringify([pin,sha(read(fileURLToPath(import.meta.url))),deps]));
const root=resolve(out,cacheKey);
mkdirSync(root,{recursive:true,mode:0o700});
if(existsSync(root+'/index.json')){
  const index=JSON.parse(read(root+'/index.json'));
  if(Object.entries(index.files).every(([f,h])=>existsSync(root+'/'+f)&&sha(read(root+'/'+f))===h)){
    console.log('cache hit',root);
    process.exit(0);
  }
}
const lines=read(resolve(src,workspace)).split('\n');
const slice=(a,b)=>lines.slice(a-1,b).join('\n');
const [engine,dd,coverage,results,,pharm]=await Promise.all(modules.map(f=>import(pathToFileURL(resolve(src,f)))));
const env={...engine,...dd,...coverage};
// Execute only the pinned pure renderer helpers. No DOM, application startup or service calls.
const pure=[slice(253,254),slice(256,290),slice(386,389),slice(393,393),slice(435,452),
 'function summary(activeLayout){'+slice(775,788)+'}',
 'function generic(p,r,choices){const kindNow=kind(p),categoricalCapture=isCategoricalResponseCapture(p)&&!usesStoredAggregateResponse(p,r);'+slice(1279,1280)+';return genericOptions}'].join('\n');
const ui=Function(...Object.keys(env),stripTypeScriptTypes(pure)+'\nreturn {summary,inputKind,indicatorChoicesFor,empty,responseComplete,generic}')(...Object.values(env));
const layouts=JSON.parse(read(resolve(src,layout)));
const mapping=JSON.parse(read(resolve(src,aliases)));
const units=layouts.map(l=>({room:l.roomId,grain:l.measurementGrain,
 headers:['No.',...ui.summary(l),l.roomId===11?'Pengukuran terisi':'Indikator terisi','Status','Tindakan'],
 fields:l.fields.map(f=>({label:f,kind:ui.inputKind(f,l),options:l.fieldOptions?.[f]??[]})),
 provider_groups:l.providerGroups?.length??0,indicators:l.indicators,aliases:mapping[l.roomId],control:l.indicatorControl}));
const dx=['','SC','ＳＣ','seksio','asphyxia','asfiksia','TB','TBC','sirosis','cirrhosis','PGTA','CKD','ESRD','STEMI','infark miokard','stroke','SNH','CVA','DM','diabetes','breast cancer','kanker payudara','mammae','tanpa temuan','admis','TB dan stroke'];
const probes=[{}, {code_only:true,code:1},{answer:'unmapped',code:null},{answer:'unmapped',source_option:true,code:null},
 {numerator:0,denominator:0},{numerator:0,denominator:5},{numerator:3,denominator:2},{numerator:1,denominator:4},
 {start:'23:50',end:'00:10'},{start:'24:70',end:'10:00'},{time:'10:00',answer:'Ya'},{minutes:-1},{minutes:0},{value:0},{occurrence:'Ya'}];
const profiles=[];
for(const path of chunks){
 const raw=read(resolve(src,path));
 let cursor=0;
 for(const [i,p] of JSON.parse(raw).entries()){
   const l=layouts.find(x=>x.roomId===p.room_id);
   const start=raw.indexOf('"code"',cursor);
   assert(start>=0);cursor=start+6;
   const options=ui.indicatorChoicesFor(p,l);
   const responses=[...probes,...options.map(o=>({answer:o.answer,code:o.code,source_option:o.source_only,source_label:o.source_label,review_required:o.review_required}))];
   const rows=responses.map((r,j)=>({id:'synthetic-'+j,room_id:p.room_id,status:j%2?'ready':'validated',record_date:j%2?'2026-01-31':'2026-02-01',core_data:{indicator_values:{[p.code]:r}}}));
   const expected=[false,true].map(include=>{
     const {profile,latestInputAt,monthlyMeanRate,...value}=results.calculateIndicatorResult(p,rows,p.profile_year,include);
     return value;
   });
   const header=String(p.schema_json?.header_label??'').trim()||p.title.trim();
   profiles.push({profile:p,ref:path+'#/'+i,line:raw.slice(0,start).split('\n').length,hash:sha(JSON.stringify(p)),
    kind:engine.resolveMeasurementKind(p),target:engine.readTarget(p),dropdown:dd.shouldUseIndicatorDropdown(p),
    initial:ui.empty(p),labels:l.indicatorOptions?.[header]??[],options,
    eligibility:dx.map(d=>coverage.isIndicatorApplicableToDiagnosis(p.indicator_type,d)),
    answers:responses.map(r=>({r,complete:ui.responseComplete(p,r),select:dd.findIndicatorDropdownSelection(options,r),generic:ui.generic(p,r,options)})),
    rows,expected});
 }
}
assert.equal(new Set(profiles.map(x=>x.profile.code)).size,profiles.length);
assert.deepEqual(new Set(units.map(x=>x.room)),new Set(profiles.map(x=>x.profile.room_id)));
const master=[{label:'A',code:1},{label:'A',code:2},{label:'B',code:null,review_required:true},{label:'D',code:3}];
const labels=['Ａ','a (code 2)','a (code 5)',' a  (code 2) ','b',' unknown ','','Ｄ (code 3)'];
const extra={master,labels,options:dd.buildIndicatorDropdownOptions({options_json:master},labels)};
const streams=['Rawat Jalan','Rawat Inap'];
const pairs=[[null,2],[1,null],[0,0],[-1,3],[5,4],[0,5],[3,4],[2,2],[2.5,5]];
const high=pairs.map(pair=>[...pair,pharm.highAlertComplianceCounts(...pair)]);
const pharmacy=profiles.filter(x=>x.profile.room_id===5).map(({profile:{code}})=>{
 const rows=['ready','validated','draft','archived'].flatMap((databaseStatus,i)=>streams.flatMap((stream,j)=>pairs.map(([n,d])=>({databaseStatus,formData:{'Alur layanan':stream},indicatorValues:{[code]:{numerator:n,denominator:d==null?null:d+i+j}}}))));
 const totals=streams.map(s=>pharm.aggregatePharmacyMetric(rows,code,s));
 return {code,rows,totals,combined:pharm.combinePharmacyMetric(...totals)};
});
const files={};
for(const [name,data] of Object.entries({units,profiles,other:{dx,extra,high,pharmacy}})){
 const f=name+'.json';put(root+'/'+f,data);files[f]=sha(read(root+'/'+f));
}
put(root+'/index.json',{pin,cacheKey,deps,files});
console.log(root,units.length,profiles.length);
