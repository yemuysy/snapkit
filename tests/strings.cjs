'use strict';
const fs = require('node:fs'),
  assert = require('node:assert/strict'),
  vm = require('node:vm');
const read = (p) => fs.readFileSync(p, 'utf8');
const js = read('ui/messages.js');
const labels = JSON.parse(
  vm.runInNewContext(js.slice(0, js.indexOf('let pref')) + 'JSON.stringify(labels)'),
);
const keys = [...js.matchAll(/\b(\w+):\s*\[/g)].map((m) => m[1]);
assert.equal(keys.length, new Set(keys).size);
for (const [key, pair] of Object.entries(labels)) {
  assert.equal(pair.length, 2, key);
  assert.ok(
    pair.every((v) => v.trim()),
    key,
  );
  const vars = (v) => (v.match(/\{\w+\}/gi) || []).sort();
  assert.deepEqual(vars(pair[0]), vars(pair[1]), key);
}
const ui = fs
  .readdirSync('ui')
  .filter((f) => /\.(html|js)$/.test(f))
  .map((f) => read('ui/' + f))
  .join('\n');
for (const [, key] of ui.matchAll(/(?:data-(?:t|label)="|\bt\(\s*["']|\bstatus\(\s*["'])(\w+)/g)) {
  assert.ok(Object.hasOwn(labels, key), key);
}
for (const file of [
  'main.rs',
  'lib.rs',
  'folders.rs',
  'hotkey.rs',
  'tray.rs',
  'native/win.rs',
  'native/region.rs',
]) {
  for (const [, key] of read('src/' + file).matchAll(/(?:Err\(|ok_or\(|\|_\| |: &str = )"(\w+)"/g)) {
    assert.ok(Object.hasOwn(labels, key), file + ' ' + key);
  }
}
const config = JSON.parse(read('tauri.conf.json'));
const version = read('Cargo.toml').match(/version\s*=\s*"([0-9.]+)"/)[1];
assert.equal(config.version, version);
assert.equal(config.productName, 'SnapKit');
assert.ok(read('ui/index.html').includes('SnapKit ' + version));
assert.ok(read('ui/mark.svg') === read('icons/mark.svg'));
console.log(keys.length, '双语文案 / bilingual messages', version);
