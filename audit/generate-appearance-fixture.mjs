// Evaluate the pinned browser-independent reader on synthetic storage.
import {execFileSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';

const [source, output] = process.argv.slice(2);
const pin = '2bf2b9c2332e50dfa253c6cc7ca1262a4f1ae311';
if (execFileSync('git', ['rev-parse','HEAD'], {cwd:source, encoding:'utf8'}).trim() !== pin) throw Error('baseline mismatch');
const {APPEARANCE_KEY, APPEARANCE_OPTIONS, readAppearancePreferences, applyAppearancePreferences} =
  await import(pathToFileURL(resolve(source,'lib/ui/appearance-preferences.ts')));
const cases = [];
function record(storage) {
  const expected = readAppearancePreferences({getItem:key=>storage[key] ?? null});
  const attributes = {};
  applyAppearancePreferences(expected, {setAttribute:(name,value)=>{attributes[name]=value;}});
  cases.push({storage, expected, attributes});
}
record({});
const legacy = {'aureka-text-size':'besar','aureka-motion':'off'};
record(legacy);
record({...legacy,'aureka-text-size':'sangat-besar'});
for (const raw of ['', '{', 'null', '[]', 'false', '0', '{}']) record({...legacy,[APPEARANCE_KEY]:raw});
for (const [key, choices] of Object.entries(APPEARANCE_OPTIONS)) {
  for (const value of [...choices, false, 0, null, '', 'obsolete', [], {}]) {
    record({...legacy,[APPEARANCE_KEY]:JSON.stringify({[key]:value, unknown:'discard'})});
  }
}
writeFileSync(output,JSON.stringify(cases));
