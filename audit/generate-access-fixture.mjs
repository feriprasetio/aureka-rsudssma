// Read only the exact pinned source's pure navigation function and source role expressions.
// Evaluate synthetic contexts, not the React app, database or production accounts.
import {execFileSync} from 'node:child_process';
import {readFileSync,writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
const [source,output]=process.argv.slice(2);
if(!source||!output)throw Error('source and output required');
if(execFileSync('git',['rev-parse','HEAD'],{cwd:source,encoding:'utf8'}).trim()!=='2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311')throw Error('baseline mismatch');
const {AUREKA_PRIMARY_NAV,AUREKA_MODULE_REGISTRY}=await import(pathToFileURL(path.resolve(source,'lib/aureka/module-registry.ts')).href);
const src=readFileSync(path.resolve(source,'components/HomeClient.tsx'),'utf8');
const start=src.indexOf(' const authorizedWorkspaceSection=');
const end=src.indexOf(' const canOpenContinuumWorkspace=',start);
if(start<0||end<0)throw Error('source navigation function not found');
const names=['MANAGER_ROLES','admin','manager','canAccessStudentOrientation','canAccessInHouseTraining','canAccessRealcost','canAccessTeam','canAccessDirectory','canAccessSettingsAudit','canAccessLegal','canManageSafety'];
const declarations=names.map(name=>{
 const line=src.split('\n').find(x=>x.trimStart().startsWith('const '+name+'=')||x.trimStart().startsWith('const '+name+' ='));
 if(!line)throw Error('missing source declaration '+name);
 return line.trim();
}).join('\n');
const compiled=stripTypeScriptTypes('(function(role,room,permissionFlags,AUREKA_PRIMARY_NAV){\n'+declarations+'\n'+src.slice(start,end)+'\nreturn authorizedWorkspaceSection;\n})', {mode:'strip'});
const sourcePolicy=new Function('return '+compiled)();
const sections={
 home:['','overview'], nara:[''], patients:['','directory','icd','los','readmisi','visite','pemulangan','case-mix','patterns','add','analysis'], clinical:['','realcost','audit-pathway','pathway-analysis','pathway-manual','audit-death','audit-clinical','result-clinical-death'], quality:['','quality-overview','audit-indicators','profile-indicators','result-unit','result-category','quality-reporting','pic-performance','quality-reconciliation','spm','sop'], safety:['','overview','incidents','investigation','fmea-reactive','survey','responses'], risk:['','overview','register','mitigation','connections','fmea','fmea-overview','profile','evaluation'], insights:[''], analytics:['','programs','priorities','proposals','timeline','recommendations'], secretariat:['','register','invitations'], staff:['','directory','team','oppe-fppe','fppe','training','student-orientation','unknown'], settings:['','profile','security','users','units','appearance','system','permissions','mydata','legal','audit']};
const roles=AUREKA_MODULE_REGISTRY[0].requiredRoles;
const layout=JSON.parse(readFileSync(path.join(source,'data/quality-audit-layout-2026.json'),'utf8'));
const rooms=layout.map(row=>row.roomId);
if(roles.length!==8 || new Set(rooms).size!==38 || !rooms.includes(30) || !rooms.includes(31))throw Error('Review role or unit drift');
const rows=[];
for(const role of roles)for(const room_id of [null,...rooms])for(let mask=0;mask<16;mask++){
 const flags={readDirectory:!!(mask&1),readPerformance:!!(mask&2),readPicPerformance:!!(mask&4),readQualityAggregate:!!(mask&8)};
 const policy=sourcePolicy(role,room_id===null?null:{id:room_id},flags,AUREKA_PRIMARY_NAV);
 const context={role,room_id,active:true,password_change_required:false,permissions_ready:true,flags};
 for(const [module,items] of Object.entries(sections))for(const section of items)rows.push({context,module,section,expected:policy(module,section)});
}
writeFileSync(output,JSON.stringify(rows));
console.log('Generated navigation policy cases:',rows.length);
