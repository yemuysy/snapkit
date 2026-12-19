'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const app = fs.readFileSync('ui/app.js', 'utf8');
const prefs = fs.readFileSync('ui/preferences.js', 'utf8');
assert.match(prefs, /let afterMode = 'manual'/);
assert.match(app, /A new capture is the next canvas/);
assert.doesNotMatch(app, /if \(!quiet && !\(await discardOK\(\)\)/);
console.log('Capture replacement default contract OK');
