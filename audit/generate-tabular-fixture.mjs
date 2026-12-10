import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const load=p=>import(pathToFileURL(path.resolve(source,p)).href);
const {parseExcelPaste}=await load('lib/aureka/excel-paste.ts');
const {detectExcelHeaderColumns}=await load('lib/aureka/excel-column-picker.ts');
const {getWorkbookRuleColumn}=await load('lib/aureka/quality-workbook-columns.ts');
const {nextBatchSizeAfterTimeout}=await load('lib/aureka/import-batching.ts');
const {buildCsvTable}=await load('lib/aureka/csv-export.ts');
const paste=[],columns=[],retry=[],csv=[];
const allowed=['Nilai','Jumlah','Café','Unit'];
for(const a of ['Nilai','nilai',' NILAI ','Jumlah','Café','CAFE','Unit','lain',''])for(const b of ['Nilai','Jumlah','Café','Unit','lain',''])for(const row of ['0\t5','"a\tb"\t2','"a\nline"\t3','"a""b"\t4','"rusak\t4']){
 const text=a+'\t'+b+'\n'+row;paste.push({text,allowed,expected:parseExcelPaste(text,allowed)});
}
for(const text of ['', 'Nilai;Jumlah\n1;2','Nilai\tJumlah','Nilai\tJumlah\r\n'+Array.from({length:501},()=> '1\t2').join('\r\n')]){
 paste.push({text,allowed,expected:parseExcelPaste(text,allowed)});
}
const cells=[{index:1,value:'A'},{index:2,value:' A '},{index:3,value:'Ｂ'},{index:26,value:'B'},{index:27,value:'C'},{index:703,value:42},{index:0,value:'X'},{index:9,value:null}];
const detected=detectExcelHeaderColumns(cells);
for(const source_header of ['A','a','B','Ｂ','C','42','unknown'])for(const occurrence of [1,2,3])for(const column_index of [null,1,2,26,27])for(const source_sheet of ['Sheet 1','Other']){
 const rule={source_header,occurrence,transform_json:{source_sheet,header_row:2,column_index}};
 columns.push({cells,rule,detected,expected:getWorkbookRuleColumn(detected,'Sheet 1',2,rule)});
}
for(const error of [null,{}, {code:'57014'},{message:'statement timeout'},{details:'QUERY TIMEOUT'},{message:'canceling statement'},{message:'timed out'},{code:'42501',message:'forbidden'}])for(const current of [1,2,3,10,20,101])for(const minimum of [0,1,2,10]){
 retry.push({error,current,minimum,expected:nextBatchSizeAfterTimeout(error,current,minimum)});
}
const values=[null,'',0,-1,1.5,-0.25,'=1+2',' +x','-text','@x','a;b','a,b','a"b','a\nb','café',true,false];
for(const a of values)for(const b of values){
 const headers=['A','B'],rows=[[a,b]];
 csv.push({headers,rows,expected:buildCsvTable(headers,rows)});
}
writeFileSync(output,JSON.stringify({paste,columns,retry,csv}));
console.log('Tabular fixtures:',paste.length,columns.length,retry.length,csv.length);
