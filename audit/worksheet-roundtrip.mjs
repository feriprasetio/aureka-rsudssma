// Use a disposable PostgreSQL server created only by worksheet-db-test.sh.
// Replace the Neon HTTP transport, retaining the actual Worker, SQL and role.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import gateway from '../crates/github-auth-gateway/index.mjs';
const id=process.env.WORKSHEET_TEST_CONTAINER;
assert.match(id,/^[a-f0-9]{64}$/);
const origin="https://feriprasetio.github.io";
const auth="Bearer "+"a".repeat(64);
const env={WORKSHEET_DATABASE_URL:"postgresql://aureka_worksheet_runtime:test@ep-fixture.c-5.ap-southeast-1.aws.neon.tech/neondb"};
globalThis.fetch=async (url,options)=>{
  assert.equal(url,'https://api.c-5.ap-southeast-1.aws.neon.tech/sql');
  const {query,params}=JSON.parse(options.body);
  assert.equal(params.length,5);
  const args=params.flatMap((v,i)=>['-v','v'+i+'='+(v??'')]);
  const input="SET ROLE aureka_worksheet_runtime; PREPARE sheet AS "+query+";\n"+
    "EXECUTE sheet(:'v0',:'v1',:'v2',"+(params[3]===null?"NULL":":'v3'")+","+(params[4]===null?"NULL":":'v4'")+");\n";
  const result=execFileSync('docker',['exec','-i',id,'psql','-qXAt','-v','ON_ERROR_STOP=1','-U','postgres','-d','aureka_ci',...args],{input,encoding:"utf8"}).trim();
  return Response.json({rows:[[result]]});
};
export async function post(body){
  return gateway.fetch(new Request('https://aureka-github-auth.feri-prasetio.workers.dev/api/v1/worksheets',{
    method:'POST',headers:{Origin:origin,Authorization:auth,'Content-Type':'application/json'},body:JSON.stringify(body)
  }),env);
}
const cases=[
  [['patterns','visite','pemulangan','readmisi','quality-overview','result-unit','quality-reporting','audit-indicators'],[2,4]],
  [['register','risk-overview'],[3,2]],
  [['fmea','fmea-overview','fmea-reactive'],[4,1,1]],
  [['incidents','investigation'],[1,2,3]],
  [['spm'],[1,0,3]],
  [['audit-pathway','pathway-analysis','pathway-manual'],[1,2,3,4]],
  [['oppe-fppe'],[1,2,3,4,5]],
  [['realcost'],Array(41).fill(1)]
];
let total=0;
for(const [sections,row] of cases)for(const section of sections){
  const key={section,month:"2026-10"};
  const create={...key,action:'save',rows:[row],revision:0};
  assert.equal((await post(create)).status,200,section);
  assert.equal((await post(create)).status,409,section);
  const loaded=await (await post({...key,action:'load'})).json();
  assert.deepEqual(loaded.rows,[row],section);
  assert.equal(loaded.revision,1);
  total++;
}
console.log(total,"worksheet sections saved, reloaded and protected against stale writes");
