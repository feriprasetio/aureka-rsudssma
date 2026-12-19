"""Replay only the three post-snapshot metadata repairs in a disposable offline container."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time

src, cache = map(Path, sys.argv[1:])
pin = 'd25b6a335add22456e0f4bfc931d59f083d61952'
index = json.loads((cache / 'index.json').read_text())
if index['pin'] != pin:
    raise ValueError('Unexpected source revision')

def digest(data):
    return hashlib.sha256(data).hexdigest()

def docker(*args, data=None):
    return subprocess.run(['docker', *args], input=data, capture_output=True,
                          check=True, timeout=180).stdout

# Never run through the clinical RPC or function definitions that follow the catalog repairs.
patches = []
for stamp, end in [('20261126110000', 50), ('20261126113000', 35), ('20261126130000', 82)]:
    file, = (src / 'supabase/migrations').glob(stamp + '*.sql')
    path = file.relative_to(src).as_posix()
    blob = subprocess.check_output(['git','-C',src,'rev-parse',pin+':'+path]).decode().strip()
    patches.append((path,blob,end))

key = digest(json.dumps([patches, index['files']['profiles.json'], digest(Path(__file__).read_bytes())]).encode())
out = cache / 'revisions.json'
manifest = cache / 'revisions.json.sha256'
if out.exists() and manifest.exists() and manifest.read_text() == key + ' ' + digest(out.read_bytes()):
    print('revision cache hit')
    sys.exit(0)
raw = (cache / 'profiles.json').read_bytes()
if digest(raw) != index['files']['profiles.json']:
    raise ValueError('Profile cache mismatch')
profiles = [e['profile'] for e in json.loads(raw)]
sql = '''CREATE SCHEMA aureka_quality;
CREATE TABLE aureka_quality.indicator_profiles AS SELECT
row_number() over() id, 'published'::text status, true is_active,
(x->>'room_id')::integer room_id,(x->>'profile_year')::integer profile_year,
x->>'code' code, x->'options_json' options_json,x->'schema_json' schema_json,
x->>'numerator_definition' numerator_definition,x->>'denominator_definition' denominator_definition
FROM jsonb_array_elements($ref$''' + json.dumps(profiles) + '''$ref$::jsonb) x;
CREATE TEMP TABLE before AS TABLE aureka_quality.indicator_profiles;
'''
for path, blob, end in patches:
    lines = subprocess.check_output(['git','-C',src,'cat-file','blob',blob]).decode().splitlines()
    sql += '\n'.join(lines[:end])+'\n'
sql += '''SELECT jsonb_agg(to_jsonb(p)-'id'-'status'-'is_active' ORDER BY p.code)
FROM aureka_quality.indicator_profiles p JOIN before b USING (id)
WHERE to_jsonb(p) IS DISTINCT FROM to_jsonb(b);'''
container = docker('run','--rm','--network','none','-d','-e','POSTGRES_HOST_AUTH_METHOD=trust',
                   'postgres:18-alpine').decode().strip()
try:
    for attempt in range(90):
        try:
            docker('exec',container,'pg_isready','-h','127.0.0.1','-U','postgres')
            break
        except subprocess.CalledProcessError:
            time.sleep(1)
    rows = json.loads(docker('exec','-i',container,'psql','-qXAt','-U','postgres','-v',
                             'ON_ERROR_STOP=1',data=sql.encode()))
finally:
    docker('stop',container)
out.write_text(json.dumps(dict(patches=patches,changes=rows),ensure_ascii=False))
manifest.write_text(key+' '+digest(out.read_bytes()))
print('Changed reference profiles',len(rows))
