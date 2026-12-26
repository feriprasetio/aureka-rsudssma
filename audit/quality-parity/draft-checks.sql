SET ROLE aureka_episode_runtime;
DO $matrix$
DECLARE
 n int; unit int; allowed boolean; result jsonb; checked int:=0;
BEGIN
 FOREACH n IN ARRAY ARRAY[1,2,3,5,6,7,8,9] LOOP
   FOR unit IN 1..38 LOOP
     allowed:=(n IN (1,5) OR (n=2 AND unit=6));
     result:=aureka_quality.episode_draft(public.test_session(n),unit,NULL);
     ASSERT result->>'status'=CASE WHEN allowed THEN '200' ELSE '403' END;
     IF NOT allowed THEN ASSERT result='{"status":403}'; END IF;
     checked:=checked+1;
   END LOOP;
 END LOOP;
 ASSERT checked=304;
END
$matrix$;
DO $test$
DECLARE
 pic text:=public.test_session(2); peer text:=public.test_session(4);
 init jsonb; req jsonb; reply jsonb; bad jsonb;
BEGIN
 ASSERT NOT has_table_privilege(current_user,'aureka_quality.quality_records','SELECT');
 ASSERT NOT has_table_privilege(current_user,'aureka_quality.quality_record_responses','INSERT');
 ASSERT NOT has_function_privilege(current_user,'aureka_quality.episode_actor(text,bigint)','EXECUTE');
 ASSERT aureka_quality.episode_draft(repeat('0',64),6,NULL)->>'status'='403';
 ASSERT aureka_quality.episode_draft(public.test_session(3),6,NULL)->>'status'='403';
 ASSERT aureka_quality.episode_draft(pic,18,NULL)->>'status'='403';
 ASSERT aureka_quality.episode_draft(public.test_session(1),18,NULL)->>'status'='200';
 ASSERT aureka_quality.episode_draft(public.test_session(1),5,NULL)->>'status'='200';
 ASSERT aureka_quality.episode_draft(public.test_session(1),99,NULL)->>'status'='403';
 init:=aureka_quality.episode_draft(pic,6,NULL);
 ASSERT init->>'status'='200' AND init->'drafts'='[]';
 req:=jsonb_build_object('id',init->'id','catalog',init->'catalog','revision',0,
     'fields',jsonb_build_object('Nama Pasien','SYNTHETIC','No. Rekam Medis','000001','Waktu Masuk','2026-01-02T02:03'),
     'answers','{"6.1":{"answer":"Sesuai","code":1},"6.2":{"answer":"Tinjau","code":null}}'::jsonb);
 ASSERT aureka_quality.episode_draft(pic,6,req||'{"status":"ready"}')->>'status'='400';
 ASSERT aureka_quality.episode_draft(pic,6,req||'{"catalog":"stale"}')->>'status'='409';
 ASSERT aureka_quality.episode_draft(pic,6,jsonb_set(req,'{answers,6.1,code}','2'))->>'status'='400';
 FOREACH bad IN ARRAY ARRAY[
   req||'{"id":"invalid"}', req||'{"revision":9999999999}', req||'{"revision":"1"}',
   req||'{"answers":{"6.1":1}}', req||'{"fields":false}',
   jsonb_set(req,'{fields,Waktu Masuk}','"2026-02-29T01:00"'),
   jsonb_set(req,'{fields,Waktu Masuk}','"2025-01-01T01:00"'),
   jsonb_set(req,'{fields,Waktu Masuk}','"invalid-date"'),
   jsonb_set(req,'{fields,Nama Pasien}',to_jsonb(repeat('é',1025)))
 ] LOOP
   ASSERT aureka_quality.episode_draft(pic,6,bad)->>'status'='400';
 END LOOP;
 ASSERT aureka_quality.episode_draft(pic,6,NULL)->'drafts'='[]';
 reply:=aureka_quality.episode_draft(pic,6,req);
 ASSERT reply->>'revision'='1';
 ASSERT aureka_quality.episode_draft(pic,6,req)->>'status'='409';
 ASSERT aureka_quality.episode_draft(peer,6,NULL)->'drafts'='[]';
 req:=req||'{"revision":1,"answers":{"6.2":{"answer":"Tinjau","code":null}}}';
 ASSERT aureka_quality.episode_draft(peer,6,req)->>'status'='409';
 reply:=aureka_quality.episode_draft(pic,6,req);
 ASSERT reply->>'revision'='2';
 ASSERT aureka_quality.episode_draft(pic,6,req)->>'status'='409';
 reply:=aureka_quality.episode_draft(pic,6,NULL)->'drafts'->0;
 ASSERT reply->'fields'=req->'fields' AND reply->'answers'=req->'answers' AND reply->>'revision'='2';
END
$test$;
RESET ROLE;
DO $test$
BEGIN
 ASSERT (SELECT count(*)=2 FROM aureka_quality.audit_log WHERE action='episode_draft_save' AND after_json::text NOT LIKE '%SYNTHETIC%');
 ASSERT (SELECT count(*)=1 FROM aureka_quality.quality_record_responses WHERE review_status='pending');
 ASSERT (SELECT count(*)=1 FROM aureka_quality.quality_records WHERE status='draft' AND review_required);
END
$test$;
-- Match the byte limit enforced by the Worker even with multibyte input.
SET ROLE aureka_episode_runtime;
DO $stock$
DECLARE
 token text:=public.test_session(1); init jsonb; req jsonb; detail text;
BEGIN
 init:=aureka_quality.episode_draft(token,22,NULL);
 req:=jsonb_build_object('id',init->'id','catalog',init->'catalog','revision',0,
     'fields',jsonb_build_object('Nama Pasien','SYNTHETIC','No. Rekam Medis','000001','Tanggal Masuk','2026-02-03'),
     'answers','{"22.2":{"answer":"Terjadi kekosongan obat","code":3}}'::jsonb);
 FOREACH detail IN ARRAY ARRAY['',E' \t',repeat('é',257)] LOOP
   ASSERT aureka_quality.episode_draft(token,22,jsonb_set(req,'{answers,22.2,free_text}',to_jsonb(detail)))->>'status'='400';
 END LOOP;
 ASSERT aureka_quality.episode_draft(token,22,NULL)->'drafts'='[]';
 req:=jsonb_set(req,'{answers,22.2,free_text}',to_jsonb(repeat('é',256)));
 ASSERT aureka_quality.episode_draft(token,22,req)->>'status'='200';
 ASSERT aureka_quality.episode_draft(token,22,NULL)#>'{drafts,0,answers}'=req->'answers';
END
$stock$;
RESET ROLE;
UPDATE aureka_quality.quality_records SET status='validated';
SET ROLE aureka_episode_runtime;
DO $test$ BEGIN
 ASSERT aureka_quality.episode_draft(public.test_session(2),6,NULL)->'drafts'='[]';
END $test$;
RESET ROLE;
UPDATE aureka_governance.role_permissions SET granted=false WHERE permission='patient.read.identifiable' AND role_code='ADMIN';
SET ROLE aureka_episode_runtime;
DO $test$ BEGIN
 ASSERT aureka_quality.episode_draft(public.test_session(1),6,NULL)->>'status'='403';
END $test$;
RESET ROLE;
UPDATE aureka_system.user_profiles SET must_change_password=true;
SET ROLE aureka_episode_runtime;
DO $test$ BEGIN
 ASSERT aureka_quality.episode_draft(public.test_session(2),6,NULL)->>'status'='403';
END $test$;
