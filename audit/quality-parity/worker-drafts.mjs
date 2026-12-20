import assert from "node:assert/strict";
const port=process.env.AUREKA_DRAFT_TEST_PORT;
assert.match(port,/^[1-9][0-9]{3,4}$/);
const endpoint="http://127.0.0.1:"+port+"/api/v1/quality/episode-drafts";
const session='a'.repeat(64);
async function send(body,expected,token=session){
 const r=await fetch(endpoint,{method:"POST",headers:{"Content-Type":"application/json","Origin":"https://aureka-rsudssma.pages.dev",Authorization:"Bearer "+token},body:JSON.stringify(body)});
 assert.equal(r.status,expected);
 assert.match(r.headers.get("cache-control"),/no-store/);
 return r.json();
}
await send({room:6},403,"b".repeat(64));
await send({room:6,actor:"other"},400);
await send({room:5},400);
for(const room of [4,6,7,12,14,18,19,20,21,22,23,24,26,27,31,32,34,35,36]){
 const data=await send({room},200);
 assert.equal(data.profiles.length,2);
 const date=({6:"Waktu Masuk",12:"Tanggal Dilayani",31:"Tanggal Berkunjung",34:"Tanggal Kunjungan",35:"Tanggal Visite"})[room]||"Tanggal Masuk";
 const fields={"Nama Pasien":"SYNTHETIC",[room===36?"No. RM":"No. Rekam Medis"]:"00001",[date]:room===6?"2026-01-03T15:00":"2026-01-03"};
 const answers={[room+".1"]:{answer:"Sesuai",code:1}};
 const save={id:data.id,revision:0,catalog:data.catalog,fields,answers};
 if(room===4){
   fields["Jenis Tindakan"]="Unknown";
   await send({room,save},400);
   fields["Jenis Tindakan"]="Cyto";
 }
 if(room===22||room===23){
   answers[room+".2"]={answer:"Terjadi kekosongan obat",code:3,free_text:""};
   await send({room,save},400);
   answers[room+".2"].free_text=" \t";
   await send({room,save},400);
   answers[room+".2"].free_text="é".repeat(257);
   await send({room,save},400);
   assert.equal((await send({room},200)).drafts.length,0);
   answers[room+".2"].free_text="Synthetic item";
 }
 if(room===26||room===34){
  answers[room+".2"]={answer:"Tinjau",code:null};
  await send({room,save},400);
  assert.equal((await send({room},200)).drafts.length,0);
  fields[room===26?"Diagnosa Tegak":"Diagnosa"]=room===26?"Stroke":"Kanker payudara";
 }
 const r=await send({room,save},200);
 assert.equal(r.id,data.id);
 assert.equal(r.revision,1);
 assert.ok(!('checks' in r));
 await send({room,save},409);
 save.revision=1;fields["Nama Pasien"]="SYNTHETIC UPDATE";
 const edited=await send({room,save},200);
 assert.equal(edited.revision,2);
 const [reloaded]=(await send({room},200)).drafts;
 assert.deepEqual(reloaded.fields,fields);
 assert.deepEqual(reloaded.answers,answers);
 console.log("WASM and isolated PostgreSQL",room,"ok");
}
