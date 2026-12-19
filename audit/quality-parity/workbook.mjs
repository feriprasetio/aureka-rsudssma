// Differential checks for standard mapped workbooks using metadata, never uploaded rows.
import {readFileSync,writeFileSync,existsSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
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
const deps=Object.fromEntries(['standard-mapped-quality-workbook','quality-import-row-filter','excel-paste'].map(n=>{
 const file='lib/aureka/'+n+'.ts';return [file,git('rev-parse',pin+':'+file)];
}));
const output=resolve(cache,'workbook.json');
const key=sha(JSON.stringify([pin,index.files,deps,sha(read(new URL(import.meta.url)))]));
if(existsSync(output)&&existsSync(output+'.sha256')&&read(output+'.sha256')===key+' '+sha(read(output))){
 console.log('workbook cache hit');process.exit(0);
}
const w=await import(pathToFileURL(resolve(src,Object.keys(deps)[0])));
const load=f=>{
 const data=read(resolve(cache,f));assert.equal(sha(data),index.files[f]);return JSON.parse(data);
};
const units=load('units.json'),profiles=load('profiles.json');
const dates=units.map(u=>[u.room,w.getStandardMappedRoomDate(u.room)??null]);
const headers=profiles.map(({profile:p})=>[p.code,w.getStandardMappedIndicatorHeader(p.code)??null]);
const columns=units.map(u=>{
 const cols=u.fields.map((f,i)=>({key:'c'+i,header:f.label}));
 const tests=[...cols.map(c=>c.header),'Missing column'].map(h=>[h,w.exactWorkbookColumn(cols,h)]);
 if(cols.length) {
   const more=[...cols,{key:'dup',header:' '+cols[0].header.toUpperCase()+' '}];
   tests.push([cols[0].header,w.exactWorkbookColumn(more,cols[0].header),more]);
 }
 return [cols,tests];
});
const inputs=profiles.flatMap(x=>x.options.map(o=>o.code==null?o.label:o.label+' (code '+o.code+')'));
inputs.push('X (Code 1) (code 1)','X (code 1) (code 2)','X (code 2','X (code x)','');
const choices=inputs.map(x=>[x,w.readCodedWorkbookChoice(x)]);
const times=[];
for(const [start,end] of [['2026-01-01','2026-01-01'],['2024-02-29','2024-03-01'],['2025-12-31','2026-01-01'],['bad','2026-01-01']]){
 for(const t of ['23:59','2.43','23:59:30',0.5,0,-1,1,'24:00','00:60','#VALUE!',null]){
   const args=[start,t,end,'00:15'];
   times.push([...args,w.getIncidentReportElapsedMinutes(...args)]);
 }
}
writeFileSync(output,JSON.stringify({key,deps,dates,headers,columns,choices,times}),{mode:0o600});
writeFileSync(output+'.sha256',key+' '+sha(read(output)),{mode:0o600});
console.log(dates.length,headers.length,columns.reduce((n,x)=>n+x[1].length,0),choices.length,times.length);
