INSERT INTO aureka_quality.indicator_profiles
SELECT gen_random_uuid(),2026,'IND-'||id,id,name,'Indikator','IMP',NULL,NULL,NULL,'=',1,NULL,NULL,'activity','{}','{}',1,
       state,true,NULL,NULL,now(),now() FROM public.master_rooms CROSS JOIN (VALUES ('published'),('retired')) t(state);
INSERT INTO aureka_quality.spm_indicators(profile_year,code,group_name,group_order,indicator_order,title,owner_room_id)
VALUES(2026,'SPM-1','A',1,1,'Umum',NULL),(2026,'SPM-2','A',1,2,'Lokal',32);
INSERT INTO aureka_quality.quality_excel_header_mappings(room_id,profile_year,importer_key,target_type,target_key,target_label,source_header,created_by,updated_by)
VALUES(30,2026,'unit','field','date','Tanggal','Tanggal',gen_random_uuid(),gen_random_uuid());
SET ROLE aureka_worksheet_runtime;
DO $$
DECLARE data jsonb:=aureka_worksheets.quality_catalog(repeat('1',64));
BEGIN
ASSERT NOT has_schema_privilege(current_user,'aureka_quality','USAGE');
ASSERT aureka_worksheets.quality_catalog('invalid')->>'status'='401';
ASSERT jsonb_array_length(data->'rooms')=2;
ASSERT jsonb_array_length(data->'profiles')=2;
ASSERT data#>>'{profiles,1,room}'='Unit 31';
ASSERT NOT ((data#>'{profiles,0}') ? 'created_by');
ASSERT jsonb_array_length(data->'spm')=1;
ASSERT jsonb_array_length(data->'mappings')=0;
END $$;
RESET ROLE;
UPDATE aureka_system.app_roles SET code='PMKP';
DO $$
DECLARE data jsonb:=aureka_worksheets.quality_catalog(repeat('1',64));
BEGIN
ASSERT jsonb_array_length(data->'profiles')=3;
ASSERT jsonb_array_length(data->'spm')=2;
ASSERT jsonb_array_length(data->'mappings')=1;
END $$;
UPDATE aureka_system.app_roles SET code='PIC';
UPDATE aureka_governance.role_permissions SET granted=false;
DO $$ BEGIN ASSERT aureka_worksheets.quality_catalog(repeat('1',64))->>'status'='401'; END $$;
UPDATE aureka_governance.role_permissions SET granted=true;
