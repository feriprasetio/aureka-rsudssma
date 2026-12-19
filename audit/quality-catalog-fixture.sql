CREATE TABLE aureka_system.user_room_assignments(user_id uuid,room_id bigint,is_active boolean);
CREATE TABLE public.master_rooms(id bigint PRIMARY KEY,code text,name text,is_active boolean,sort_order integer);
INSERT INTO public.master_rooms SELECT n,'U'||n,'Unit '||n,true,n FROM generate_series(30,32) n;
INSERT INTO aureka_system.user_room_assignments SELECT id,31,true FROM aureka_auth.auth_users;
INSERT INTO aureka_system.user_room_assignments SELECT id,32,false FROM aureka_auth.auth_users;
CREATE SCHEMA aureka_quality;
CREATE SCHEMA aureka_governance;
CREATE TABLE aureka_governance.role_permissions(role_code text,permission text,granted boolean);
INSERT INTO aureka_governance.role_permissions VALUES ('PIC','quality.read.aggregate',true),('PMKP','quality.read.aggregate',true);
