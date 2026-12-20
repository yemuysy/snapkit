'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const app = fs.readFileSync('ui/app.js', 'utf8');
const prefs = fs.readFileSync('ui/preferences.js', 'utf8');
assert.match(prefs, /let afterMode = 'manual'/);
assert.match(app, /A new capture is the next canvas/);
assert.doesNotMatch(app, /if \(!quiet && !\(await discardOK\(\)\)/);
assert.match(app, /Quick captures stay on the current canvas only/);
assert.doesNotMatch(app, /if \(quiet && !\(await send\('stash'\)\)\)/);
console.log('Capture replacement and no-implicit-stash contract OK');

assert.match(fs.readFileSync('src/background.rs', 'utf8'), /Temporary Captures/);
assert.match(fs.readFileSync('src/background.rs', 'utf8'), /\"shelf\"/);
assert.match(fs.readFileSync('ui/preferences.js', 'utf8'), /payload === 'shelf'/);
console.log('Tray shelf entry contract OK');

const main = fs.readFileSync('src/main.rs', 'utf8');
assert.match(main, /encode_ref\(&frame\)/);
assert.match(main, /copy_rgba\(owner, &frame\)/);
console.log('Automatic clipboard publish contract OK');

assert.match(main, /clipboard-status/);
assert.match(main, /copy_rgba\(owner, &frame\)\.is_ok\(\)/);
console.log('Clipboard failure recovery contract OK');
