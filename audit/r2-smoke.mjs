#!/usr/bin/env node
// Private R2 operational smoke test, not application or release approval.
// Node >=20. Default read-only; --roundtrip writes/deletes only a UUID-named
// synthetic object. --self-test uses no network. Supply CLOUDFLARE_ACCOUNT_ID
// and CLOUDFLARE_API_TOKEN privately; never commit credentials.
import { randomUUID } from "node:crypto";
async function verify(api,roundtrip,id){
 const bucket="/r2/buckets/aureka-storage-production", prefix="_aureka_synthetic_probe/";
 const require=(ok,msg)=>{if(!ok)throw Error(msg);};
 const [managed,custom,life,worker]=await Promise.all([api("GET",bucket+"/domains/managed"),api("GET",bucket+"/domains/custom"),api("GET",bucket+"/lifecycle"),api("GET","/workers/scripts/aureka-rsudssma/settings")]);
 require(managed.enabled===false,"Public R2 domain enabled");
 require(Array.isArray(custom.domains)&&custom.domains.length===0,"Unexpected R2 custom domain");
 require(worker.bindings?.filter(b=>b.type==="r2_bucket"&&b.name==="STORAGE"&&b.bucket_name==="aureka-storage-production").length===1,"Missing STORAGE binding");
 require(life.rules?.some(r=>r.enabled&&r.conditions?.prefix===prefix&&r.deleteObjectsTransition?.condition?.type==="Age"&&r.deleteObjectsTransition.condition.maxAge===86400),"Missing probe cleanup");
 require(life.rules.some(r=>r.enabled&&(r.conditions?.prefix??"")===""&&r.abortMultipartUploadsTransition?.condition?.type==="Age"&&r.abortMultipartUploadsTransition.condition.maxAge===604800),"Missing multipart cleanup");
 require(life.rules.filter(r=>r.enabled&&r.deleteObjectsTransition).every(r=>r.conditions?.prefix===prefix),"Unexpected deletion policy; review retention");
 const report={configuration:"passed",roundtrip:"not_requested"};
 if(!roundtrip)return report;
 require(/^[a-f0-9-]{36}$/.test(id),"Invalid synthetic identifier");
 const key=prefix+id+".txt",path=bucket+"/objects/"+key,query="?prefix="+encodeURIComponent(key),payload="AUREKA synthetic R2 smoke test "+id+"; no patient data.";
 const before=await api("GET",bucket+"/objects"+query);
 require(Array.isArray(before)&&before.length===0,"Synthetic key already exists");
 let uploaded=false;
 try{
   const result=await api("PUT",path,payload);uploaded=true;
   require(result.key===key&&Number(result.size)===payload.length,"Upload metadata mismatch");
   require(await api("GET",path,undefined,true)===payload,"Readback mismatch");
   const objects=await api("GET",bucket+"/objects"+query);
   require(Array.isArray(objects)&&objects.length===1&&objects[0].key===key,"List mismatch");
   report.roundtrip="passed";
 }finally{
   if(!uploaded){try{uploaded=await api("GET",path,undefined,true)===payload;}catch{}}
   if(uploaded){await api("DELETE",path);const after=await api("GET",bucket+"/objects"+query);require(Array.isArray(after)&&after.length===0,"Cleanup verification failed");report.cleanup=true;}
 }
 return report;
}
function fixture(){
 const objects=new Map(),prefix="_aureka_synthetic_probe/";
 const config={managed:{enabled:false},custom:{domains:[]},life:{rules:[{enabled:true,conditions:{prefix},deleteObjectsTransition:{condition:{type:"Age",maxAge:86400}}},{enabled:true,conditions:{prefix:""},abortMultipartUploadsTransition:{condition:{type:"Age",maxAge:604800}}}]},worker:{bindings:[{type:"r2_bucket",name:"STORAGE",bucket_name:"aureka-storage-production"}]}};
 const api=async(m,p,b,raw)=>{
  if(p.endsWith("/domains/managed"))return config.managed;
  if(p.endsWith("/domains/custom"))return config.custom;
  if(p.endsWith("/lifecycle"))return config.life;
  if(p.endsWith("/settings"))return config.worker;
  if(p.includes("/objects?"))return Array.from(objects.keys()).map(key=>({key}));
  const key=p.split("/objects/")[1];
  if(m==="PUT"){objects.set(key,b);return {key,size:String(b.length)};}
  if(m==="DELETE"){objects.delete(key);return {key};}
  if(m==="GET"&&raw&&objects.has(key))return objects.get(key);
  throw Error("Fixture not found");
 };
 return {api,config,objects};
}
async function selfTest(){
 const id="12345678-1234-1234-1234-123456789abc",x=fixture();
 const r=await verify(x.api,true,id);
 if(r.roundtrip!=="passed"||!r.cleanup||x.objects.size!==0)throw Error("Roundtrip fixture failed");
 const changes=[f=>f.config.managed.enabled=true,f=>f.config.custom.domains.push({}),f=>f.config.worker.bindings=[],f=>f.config.life.rules=[],f=>f.config.life.rules.push({enabled:true,conditions:{prefix:""},deleteObjectsTransition:{}})];
 for(const change of changes){const f=fixture();change(f);let failed=false;try{await verify(f.api,true,id);}catch{failed=true;}if(!failed||f.objects.size!==0)throw Error("Negative fixture failed");}
 const f=fixture();let failed=false;try{await verify((m,p,b,raw)=>m==="GET"&&raw?"corrupt":f.api(m,p,b,raw),true,id);}catch{failed=true;}if(!failed||f.objects.size!==0)throw Error("Mismatch cleanup failed");
 return {passed:7};
}
async function main(){
 const args=process.argv.slice(2);
 if(args.length===1&&args[0]==="--self-test"){console.log(JSON.stringify(await selfTest()));return;}
 if(args.length>1||args.length===1&&args[0]!=="--roundtrip")throw Error("Use no flag, --roundtrip, or --self-test");
 const account=process.env.CLOUDFLARE_ACCOUNT_ID, token=process.env.CLOUDFLARE_API_TOKEN;
 if(!account||!(/^[a-f0-9]{32}$/i.test(account))||!token)throw Error("Private Cloudflare credentials required");
 const api=async(method,path,body,raw=false)=>{
  const headers={Authorization:"Bearer "+token};
  if(body!==undefined)headers["Content-Type"]="text/plain";
  const res=await fetch("https://api.cloudflare.com/client/v4/accounts/"+account+path,{method,headers,body,signal:AbortSignal.timeout(20000),redirect:"error"});
  if(!res.ok)throw Error("Cloudflare "+method+" failed: HTTP "+res.status);
  if(raw)return res.text();
  const envelope=await res.json();
  if(envelope.success!==true)throw Error("Cloudflare "+method+" rejected");
  return envelope.result;
 };
 console.log(JSON.stringify(await verify(api,args[0]==="--roundtrip",randomUUID()),null,2));
}
main().catch(e=>{console.error(e instanceof Error?e.message:"R2 check failed");process.exitCode=1;});
