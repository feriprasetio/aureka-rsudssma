// Independent cache for workspace layout inputs and boundary cases.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFileSync,writeFileSync,existsSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {stripTypeScriptTypes} from 'node:module';
const [src,out]=process.argv.slice(2);
const pin='d25b6a335add22456e0f4bfc931d59f083d61952';
const read=f=>readFileSync(f,'utf8');
const index=JSON.parse(read(resolve(out,'index.json')));
const git=(...args)=>execFileSync('git',args,{cwd:src,encoding:'utf8'}).trim();
assert.equal(index.pin,pin);
assert.equal(git('rev-parse','HEAD'),pin);
assert.equal(git('status','--porcelain','--untracked-files=no'),'');
const complaint='lib/aureka/complaint-logbook.ts';
const blob=git('rev-parse',pin+':'+complaint);
const sha=s=>createHash('sha256').update(s).digest('hex');
const key=sha(JSON.stringify([pin,index.cacheKey,blob,sha(read(new URL(import.meta.url)))]));
const file=resolve(out,'layout.json');
if(existsSync(file)&&existsSync(file+'.sha256')&&read(file+'.sha256')===key+' '+sha(read(file))){
  console.log('layout cache hit');process.exit(0);
}
const {calculateInclusiveDurationDays}=await import(pathToFileURL(resolve(src,complaint)));
const lines=read(resolve(src,'components/QualityIndicatorWorkspace.tsx')).split('\n');
const srcFn=[[252,253],[393,393],[466,495]].map(([a,b])=>lines.slice(a-1,b).join('\n')).join('\n');
const compute=Function('calculateInclusiveDurationDays',stripTypeScriptTypes(srcFn)+'\nreturn computedField')(calculateInclusiveDurationDays);
const layouts=JSON.parse(read(resolve(src,'data/quality-audit-layout-2026.json')));
const cases=[];
const units=JSON.parse(read(resolve(out,"units.json")));
for(const l of layouts){
  const probes=[{},...[
    ['2024-02-28','2024-03-01'],['2025-12-31','2026-01-01'],['2026-01-01','2026-01-01'],
    ['2024-02-29','2025-02-28'],['2024-02-29','2025-03-01']].map(([a,b])=>({
      'Tanggal Masuk':a,'Tanggal Keluar':b,'Tanggal Aduan':a,'Tanggal Tindak Lanjut':b,'Tanggal Lahir':'2000-02-29'})),
    ...[['23:59','00:05',true],['23:59','00:05',false],['00:00','23:59',false],['24:00','00:30',true]].map(([a,b,o])=>({
      'Waktu Permintaan':a,'Waktu Diantar':b,__kecepatan_respon_overnight:o}))];
  const unit=units.find(u=>u.room===l.roomId);
  const computed=unit.fields.filter(f=>f.kind==='computed').flatMap(f=>probes.map(data=>({field:f.label,data,expected:compute(f.label,data,l)})));
  // Only presence of provider groups and option lists is needed for type detection.
  cases.push({layout:{roomId:l.roomId,fields:l.fields,fieldTypes:l.fieldTypes,fieldOptions:Object.fromEntries(
    Object.entries(l.fieldOptions??{}).map(([k,v])=>[k,v.length?[true]:[]])),providerGroups:l.providerGroups?.length?[true]:[]},computed});
}
writeFileSync(file,JSON.stringify({key,blob,cases}),{mode:0o600});
writeFileSync(file+'.sha256',key+' '+sha(read(file)),{mode:0o600});
console.log('layout',cases.length,cases.flatMap(c=>c.computed).length);
