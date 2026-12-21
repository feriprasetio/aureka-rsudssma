// Source locations only. Do not export arguments, SQL bodies, stored values or records.
// Run after source-graph.mjs SOURCE OUT PARSER --candidate. Write outside both trees.
import {execFileSync} from 'node:child_process';
import {createRequire} from 'node:module';
import {readFileSync, writeFileSync, createWriteStream} from 'node:fs';
import path from 'node:path';
import {once} from 'node:events';

const [source, out, parser] = process.argv.slice(2).map(x => path.resolve(x));
const target = process.cwd();
if ([source,target].some(dir => out === dir || out.startsWith(dir+path.sep))) throw Error('Use an external evidence directory');
const ts = createRequire(path.join(parser,'package.json'))('typescript');
if (ts.version !== '5.9.3') throw Error('Use the audit parser version');
const graph = JSON.parse(readFileSync(path.join(out,'source-graph.json')));
const git = (cwd,...args) => execFileSync('git',args,{cwd,encoding:'utf8',maxBuffer:16*1024*1024}).trim();
const sha = git(source,'rev-parse','HEAD'), targetSha = git(target,'rev-parse','HEAD');
if (sha !== graph.baseline || sha !== 'd25b6a335add22456e0f4bfc931d59f083d61952' || git(source,'status','--porcelain')) throw Error('Expected clean candidate source');
const counts = {}, runtime = [], seen = new Set();
const ledger = createWriteStream(path.join(out,'objects.jsonl'));
async function inspect(root, file, blob, classification) {
  const legacy = root===source;
  const code = readFileSync(path.join(root,file),'utf8');
  const side = legacy ? 'source' : 'target';
  const lines = [0];
  for (const m of code.matchAll(/\n/g)) lines.push(m.index+1);
  function line(offset) {
    let low=0, high=lines.length;
    while(low<high) {
      const mid=(low+high)>>>1;
      if(lines[mid]<=offset) low=mid+1; else high=mid;
    }
    return low;
  }
  let pending=false;
  function add(type,start,end) {
    const id=[side,file,start,type].join(':');
    if (seen.has(id)) return;
    seen.add(id);
    const range=[line(start),line(end-1)];
    counts[side] ??= {};
    counts[side][type]=(counts[side][type]||0)+1;
    const row={object_id:id,object_type:type,classification,blob,source_commit:sha,
      source_path_and_lines:legacy?[file,...range]:null,source_runtime_evidence:null,
      role:null,unit_scope:null,preconditions:null,expected_behavior:null,
      target_sha:targetSha,target_path:legacy?null:file,target_lines:legacy?null:range,
      test_id:null,test_environment:'static',observed_result:'candidate location',
      status:'partial',blocker:'Requires runtime trace, counterpart and executable evidence',
      approved_change_reference:null};
    if(!ledger.write(JSON.stringify(row)+'\n')) pending=true;
  }
  if (file.endsWith('.sql')) {
    // Lexical candidates include conditional DDL and changes within stored routines.
    for (const m of code.matchAll(/\b(?:create(?:\s+or\s+replace)?(?:\s+unique)?(?:\s+materialized)?\s+(function|procedure|table|type|index|trigger|view|policy|schema|sequence)|alter\s+table|references|constraint|grant|revoke|enable\s+row\s+level\s+security|cron\.schedule|storage\.buckets)\b/gi)) {
      add('sql.'+(m[1]||m[0]).toLowerCase().replace(/\s+/g,'_'),m.index,m.index+m[0].length);
    }
  } else if(file.endsWith('.rs')) {
    for (const m of code.matchAll(/\b(fn|struct|enum|trait)\s+\w+|<(button|form|input|textarea|select|dialog|table|a)\b|\bon:(\w+)\s*=/g)) {
      add('rust.'+(m[1]||m[2]||m[3]),m.index,m.index+m[0].length);
    }
  } else {
    const ast=ts.createSourceFile(file,code,ts.ScriptTarget.Latest,true);
    if(ast.parseDiagnostics.length) throw Error('Cannot parse '+file);
    const functions=[], imports=new Set();
    function visit(n) {
      const record=type=>add(type,n.getStart(ast),n.end);
      if(ts.isImportDeclaration(n)) {
        record('import');
        const spec=n.moduleSpecifier.text;
        if (/^[@a-zA-Z.][@a-zA-Z0-9_./-]*$/.test(spec)) imports.add(spec);
      }
      if(ts.isFunctionLike(n) && n.body) {
        record('function');
        functions.push([line(n.getStart(ast)),line(n.end-1)]);
      }
      if(ts.isJsxOpeningElement(n)||ts.isJsxSelfClosingElement(n)) {
        const tag=n.tagName.getText(ast);
        record('jsx.'+(/^(button|form|input|textarea|select|dialog|a|table|option|details|summary|label)$/.test(tag)?tag:'element'));
      }
      if(ts.isJsxAttribute(n)&&/^on[A-Z]/.test(n.name.getText(ast))) record('event.'+n.name.getText(ast));
      if(ts.isCallExpression(n)) {
        const callee=n.expression;
        const name=ts.isPropertyAccessExpression(callee)?callee.name.text:callee.text;
        if(/^(getItem|setItem|removeItem|clear|rpc|invoke|from|schema|channel|select|insert|update|upsert|delete|upload|download|createSignedUrl|fetch|sort|filter|print|open|round|floor|ceil|toFixed|addEventListener|pushState|replaceState)$/.test(name)) record('call.'+name);
        if(callee.kind===ts.SyntaxKind.ImportKeyword) record('import.dynamic');
      }
      ts.forEachChild(n,visit);
    }
    visit(ast);
    if(!legacy) runtime.push({file,blob,classification,imports:[...imports],functions});
  }
  if(pending) await once(ledger,'drain');
}
for(const entry of graph.entries) {
  if((entry.application_graph||entry.edge_candidate_graph)&&/\.[cm]?[jt]sx?$/.test(entry.path)
    || /^supabase\/migrations\/.*\.sql$|^crates\/.*\.rs$/.test(entry.path)) {
    await inspect(source,entry.path,entry.sha,entry.classification);
  }
}
for(const row of git(target,'ls-tree','-r','HEAD').split('\n')) {
  const [meta,file]=row.split('\t');
  if (!/^(apps|crates|db|neon-functions)\/|^neon\.ts$/.test(file)|| /\.test\.mjs$/.test(file)) continue;
  if(!/\.(rs|sql|[cm]?[jt]sx?)$/.test(file)) continue;
  if(git(target,'hash-object',file)!==meta.split(' ')[2]) throw Error('Uncommitted target input '+file);
  await inspect(target,file,meta.split(' ')[2],'conditional');
}
ledger.end();
await once(ledger,'finish');
const summary={source_sha:sha,target_sha:targetSha,counts,runtime,locations:seen.size,
  limitations:'Static candidates include test and inactive code. SQL and Rust are lexical. No verified behavior or authorization inferred.'};
writeFileSync(path.join(out,'inventory.json'),JSON.stringify(summary,null,2)+'\n');
console.log(sha,targetSha,seen.size);
