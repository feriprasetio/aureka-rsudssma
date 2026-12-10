// Synthetic fixture generator using the exact pinned source.
import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(!source||!output)throw Error('source and output required');
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const {calculateSpmMonthly:calc,aggregateSpmMonths:aggregate}=await import(pathToFileURL(path.resolve(source,'lib/aureka/spm-engine.ts')).href);
const methods=['ratio','time_average','score_to_percent','manual_value','no_event_rate'];
const indicators=methods.flatMap(method=>['weighted_ratio','monthly_average','weighted_mean','derived_ratio'].map(aggregation=>({calculation_config:{method,aggregation,multiplier:100,scale_max:4,result_unit:'%'},target_operator:'>=',target_value:80})));
indicators.push(...['quality_linked','quality_denominator_linked'].map(source_mode=>({source_mode,calculation_config:{method:'ratio',multiplier:100},target_operator:'≥',target_value:'80,0'})));
indicators.push({}, {calculation_config:{method:'score_to_percent',scale_max:0}}, ...['=','<','<=','>','≥','≤','unknown'].map(target_operator=>({target_operator,target_value:'1,25',calculation_config:{method:'manual_value'}})));
const values=[null,0,1,4,10,-1,1.25,'2,5',' 3 ','', '0x10','0b10','0o10','junk',true];
const inputs=[null,{},...values.flatMap((numerator,i)=>[0,1,4,10,null,-1].map(denominator=>({numerator,denominator,score_mean:numerator,respondents:denominator,value:values[(i+2)%values.length]})))];
const summaries=[null,{visite:[{month:1,numerator:1,denominator:4}],falls:[{month:1,denominator:5}]},{visite:[{month:1,numerator:5,denominator:4}],falls:[{month:1,denominator:0}]},{visite:[{month:1,numerator:-1,denominator:null}],falls:[{month:1,denominator:-1}]},{visite:[{month:'1',numerator:'1,5',denominator:2}],falls:[{month:'1',denominator:7}]}];
const monthly=indicators.flatMap((indicator,i)=>inputs.map((input,j)=>{
 const summary=summaries[(i+j)%summaries.length];const month=j%3===0?2:1;
 return {indicator,input,summary,month,expected:calc(indicator,input,summary,month)};
}));
const annual=indicators.flatMap((indicator,i)=>[0,1,3,12].map(n=>{
 const months=Array.from({length:n},(_,j)=>({input:inputs[(i*3+j*7)%inputs.length],summary:summaries[(i+j)%summaries.length],month:j+1}));
 return {indicator,months,expected:aggregate(indicator,months.map(m=>calc(indicator,m.input,m.summary,m.month)))};
}));
writeFileSync(output,JSON.stringify({monthly,annual}));
console.log(JSON.stringify({monthly:monthly.length,annual:annual.length}));
