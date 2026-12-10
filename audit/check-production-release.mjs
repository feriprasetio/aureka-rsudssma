// Fail closed. This is an explicit operator check, not a deployment workflow.
import {readFileSync} from 'node:fs';
const state=JSON.parse(readFileSync(new URL('../migration-state.json',import.meta.url),'utf8'));
if(state.release_allowed!==true){
 console.error('Production release blocked by migration-state.json');
 process.exit(1);
}
const required=['functional_parity','security','production_data_reconciliation','performance','rollback','uat','production_cutover_approval'];
const evidence=state.production_release_evidence??{};
for(const name of required){
 const item=evidence[name];
 if(!item||item.result!=='pass'||typeof item.reference!=='string'||!item.reference.trim()){
  console.error('Production gate not evidenced:',name);
  process.exit(1);
 }
}
console.log('Recorded release gates present; independent human verification still required.');
