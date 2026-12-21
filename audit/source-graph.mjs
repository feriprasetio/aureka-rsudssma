// Migration-only inspection tool. Never imported by application runtime.
import { execFileSync } from 'node:child_process';
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';

// The historical run stays pinned by default. Candidate evidence is separate.
const candidate = process.argv[5] === '--candidate';
const baseline = candidate ? 'd25b6a335add22456e0f4bfc931d59f083d61952' : '2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311';
const [sourceArg, outputArg, parserArg] = process.argv.slice(2);
if (!sourceArg || !outputArg || !parserArg) throw new Error('Usage: node audit/source-graph.mjs SOURCE OUTPUT PARSER_DIR');
const source = path.resolve(sourceArg), output = path.resolve(outputArg);
if (output === source || output.startsWith(source + path.sep)) throw new Error('Report must be outside source checkout');
const git = (...args) => execFileSync('git', args, {cwd: source, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024});
if (git('rev-parse', 'HEAD').trim() !== baseline) throw new Error('Source baseline mismatch');
const tracked = git('ls-tree', '-r', '-z', 'HEAD').split('\0').filter(Boolean).map(record => {
  const [mode, type, sha] = record.slice(0, record.indexOf('\t')).split(' ');
  return {path: record.slice(record.indexOf('\t') + 1), mode, type, sha};
});
const blobs = tracked.filter(x => x.type === 'blob');
const known = new Set(blobs.map(x => x.path));
if (blobs.length !== (candidate ? 1273 : 1270) || known.size !== blobs.length || tracked.length !== blobs.length) throw new Error('Pinned inventory mismatch');
const require = createRequire(path.join(path.resolve(parserArg), 'package.json'));
const ts = require('typescript');
if (ts.version !== '5.9.3' || !ts.sys || typeof ts.createSourceFile !== 'function') throw new Error('Unexpected TypeScript audit parser version/API');
const config = ts.readConfigFile(path.join(source, 'tsconfig.json'), ts.sys.readFile);
if (config.error) throw new Error('Unable to read source tsconfig');
const parsed = ts.parseJsonConfigFileContent(config.config, ts.sys, source);
const opts = parsed.options;
const roots = ['app/page.tsx','app/layout.tsx','app/lapor/page.tsx','next.config.mjs','scripts/build-quality-worker.mjs','scripts/build-realcost-worker.mjs','lib/aureka/quality-results.worker.ts','lib/aureka/realcost-import.worker.ts'];
const missingRoots = roots.filter(x => !known.has(x));
if (missingRoots.length) throw new Error('Missing known source roots: '+missingRoots.join(','));
const edgeRoots = [...known].filter(x => /^supabase\/functions\/[^/]+\/index\.ts$/.test(x)).sort();
const imports = [], unresolved = [], observations = [], visited = new Map();
const relevant = /\.(?:[cm]?[jt]sx?|css)$/i;
const rootRelative = p => path.relative(source, p).split(path.sep).join('/');
function resolveLocal(from, spec) {
  const clean = spec.split(/[?#]/)[0];
  if (!clean) return null;
  const abs = path.resolve(source, from);
  const tsResolved = ts.resolveModuleName(clean, abs, opts, ts.sys).resolvedModule?.resolvedFileName;
  if (tsResolved) {
    const rel = rootRelative(tsResolved);
    if (known.has(rel)) return rel;
  }
  let stem;
  if (clean.startsWith('@/')) stem = clean.slice(2);
  else if (clean.startsWith('.')) stem = path.posix.normalize(path.posix.join(path.posix.dirname(from), clean));
  else if (clean.startsWith('/')) stem = 'public/'+clean.slice(1);
  else return null;
  const guesses = [stem, stem.replace(/\.js$/, '.ts'), stem.replace(/\.js$/, '.tsx'), ...['.ts','.tsx','.mjs','.js','.css','.json','/index.ts','/index.tsx'].map(x=>stem+x)];
  return guesses.find(x=>known.has(x)) || null;
}
function add(from, spec, kind, mode, queue) {
  const to = resolveLocal(from, spec);
  if (to) { imports.push({from,to,kind,mode}); if (relevant.test(to)) queue.push([to,mode]); return; }
  if (/^(?:\.|@\/|\/)/.test(spec)) unresolved.push({from,kind,mode,reason:'unresolved local reference'});
}
function scan(queue) {
  for (let i=0;i<queue.length;i++) {
    const [file, mode]=queue[i];
    const key=mode+':'+file;
    if (visited.has(key)) continue;
    visited.set(key,true);
    if (!relevant.test(file)) continue;
    const text=readFileSync(path.join(source,file),'utf8');
    if (file.endsWith('.css')) {
      for (const m of text.matchAll(/@import\s+(?:url\(\s*)?['"]([^'"]+)['"]/g)) add(file,m[1],'css-import',mode,queue);
      for (const m of text.matchAll(/url\(\s*['"]?([^'")\s]+)['"]?\s*\)/g)) if (!m[1].startsWith('data:')) add(file,m[1],'css-url',mode,queue);
      continue;
    }
    const ast=ts.createSourceFile(file,text,ts.ScriptTarget.Latest,true);
    if (ast.parseDiagnostics.length) unresolved.push({from:file,kind:'parse',mode,reason:'TypeScript parser diagnostics'});
    const literal=n=>n&&(ts.isStringLiteral(n)||ts.isNoSubstitutionTemplateLiteral(n))?n.text:null;
    function visit(n) {
      if (ts.isImportDeclaration(n)||ts.isExportDeclaration(n)) {
        const v=literal(n.moduleSpecifier); if(v!==null) add(file,v,n.isTypeOnly||n.importClause?.isTypeOnly?'type':'static',mode,queue);
      }
      if (ts.isImportEqualsDeclaration(n)&&ts.isExternalModuleReference(n.moduleReference)) {
        const v=literal(n.moduleReference.expression); if(v!==null) add(file,v,'import-equals',mode,queue);
      }
      if (ts.isCallExpression(n)) {
        const f=n.expression;
        if (f.kind===ts.SyntaxKind.ImportKeyword||(ts.isIdentifier(f)&&f.text==='require')) {
          const kind=f.kind===ts.SyntaxKind.ImportKeyword?'dynamic':'require', v=literal(n.arguments[0]);
          if(v!==null) add(file,v,kind,mode,queue); else unresolved.push({from:file,kind,mode,reason:'computed module specifier'});
        }
        if(ts.isPropertyAccessExpression(f)&&['rpc','invoke','from','schema','channel'].includes(f.name.text)) {
          const v=literal(n.arguments[0]);
          // Retain method, line and literal/computed flag only; never export values or data.
          observations.push({from:file,method:f.name.text,line:ast.getLineAndCharacterOfPosition(n.getStart(ast)).line+1,literal:v!==null,mode});
        }
      }
      ts.forEachChild(n,visit);
    }
    visit(ast);
  }
}
scan(roots.map(x=>[x,'application']));
scan(edgeRoots.map(x=>[x,'edge-candidate']));
const runtime=new Set(imports.filter(x=>x.mode==='application').map(x=>x.to));
for(const x of roots) runtime.add(x);
const edge=new Set(imports.filter(x=>x.mode==='edge-candidate').map(x=>x.to));
for(const x of edgeRoots) edge.add(x);
const entries=blobs.map(b=>{
  let classification='UNVERIFIED';
  if (/^tests\/|^supabase\/tests\//.test(b.path)) classification='TEST';
  else if (/^supabase\/migrations\/|^docs\/|^\.figma\//.test(b.path)||b.path.endsWith('.md')) classification='REFERENCE';
  else if (/^crates\/aureka-engine\//.test(b.path)||edge.has(b.path)||runtime.has(b.path)) classification='CONDITIONAL';
  return {path:b.path,sha:b.sha,classification,application_graph:runtime.has(b.path),edge_candidate_graph:edge.has(b.path)};
});
const counts={}; for(const e of entries) counts[e.classification]=(counts[e.classification]||0)+1;
mkdirSync(output,{recursive:true});
const write=(file,data)=>writeFileSync(path.join(output,file),JSON.stringify(data,null,2)+'\n');
write('source-graph.json',{baseline,status:'static_graph_only_not_migration_gate',roots,edgeRoots,scanned_file_modes:visited.size,counts,entries,imports,unresolved,observations,limitations:['Static AST and CSS graph only; no runtime or production proof.','No inferred DEAD classification.','Computed paths, assets, feature flags, SQL and role access require manual review.','No source contents or data values exported.']});
console.log(JSON.stringify({baseline,files:entries.length,scanned_file_modes:visited.size,counts,imports:imports.length,unresolved:unresolved.length,api_observations:observations.length}));

// Persist compact metadata in CI logs for reproducible manifest checkpointing.
for(let i=0;i<entries.length;i+=100) console.log('AUREKA_GRAPH_CHUNK '+JSON.stringify(entries.slice(i,i+100).map(e=>[e.path,e.sha,e.classification,e.application_graph,e.edge_candidate_graph])));
