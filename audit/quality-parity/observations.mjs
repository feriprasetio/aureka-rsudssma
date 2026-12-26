// Per-observation oracle. Aggregation alone could hide inverted codes.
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
const output=resolve(cache,'observations.json');
const key=sha(JSON.stringify([pin,index.files['profiles.json'],index.deps,sha(read(new URL(import.meta.url)))]));
if(existsSync(output)&&existsSync(output+'.sha256')&&read(output+'.sha256')===key+' '+sha(read(output))){
 console.log('observation cache hit');process.exit(0);
}
const {calculateIndicatorResult}=await import(pathToFileURL(resolve(src,'lib/aureka/quality-results-engine.ts')));
const raw=read(resolve(cache,'profiles.json'));
assert.equal(sha(raw),index.files['profiles.json']);
const cases=JSON.parse(raw).map(({profile,rows})=>({
 code:profile.code,results:rows.map(row=>{
   const result=calculateIndicatorResult(profile,[row],2026,true);
   return [result.annualNumerator,result.annualDenominator,result.annualRate,result.observations,result.targetMet];
 })
}));
writeFileSync(output,JSON.stringify({key,cases}),{mode:0o600});
writeFileSync(output+'.sha256',key+' '+sha(read(output)),{mode:0o600});
console.log(cases.length,cases.reduce((n,x)=>n+x.results.length,0));
