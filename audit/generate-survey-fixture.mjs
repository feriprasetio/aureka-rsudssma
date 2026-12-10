import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const {aggregateSafetyCultureResponses:aggregate}=await import(pathToFileURL(path.resolve(source,'lib/patient-safety/survey-aggregation.ts')).href);
const cases=[];
const values=[null,0,1,2,3,4,5,6,1.25,'4',' 3 ','invalid',true,false];
for(const minimum of [1,2,3,5,10])for(let count=0;count<=20;count++){
 const input=Array.from({length:count},(_,i)=>({survey_period:i%4===0?' 2026 ':'2026',unit_name:i%3===0?'B':'A',answers:{E1:values[(count+i)%values.length]},private:'synthetic'}));
 for(const rows of [input,input.map(r=>({...r,unit_name:'A',answers:{E1:4}}))]){
  let expected;try{expected={ok:aggregate(rows,minimum)}}catch{expected={error:true}}
  cases.push({input:rows,minimum,expected});
 }
}
writeFileSync(output,JSON.stringify(cases));
console.log('Survey synthetic cases:',cases.length);
