'use strict';
const hotNames = ['area', 'pinCurrent', 'active', 'fullPin'];
const defaults = hotNames.map((_, i) => 'Ctrl+' + (1 + i));
const currentKeys = [...defaults],
  bound = [false, false, false, false];
let recording = -1,
  updating = false,
  readyKeys = false,
  failedKeys = false;
function reportPrefs(err = '') {
  const msg = err && Object.hasOwn(labels, err) ? err : err ? 'prefsFailed' : '';
  $('perror').textContent = msg ? t(msg) : '';
}
function showKeys() {
  hotNames.forEach((label, i) => {
    const b = $('bind' + i),
      c = $('key' + i);
    c.checked = bound[i];
    b.textContent = i === recording ? t('record') : currentKeys[i];
    b.setAttribute('aria-label', t(label) + ' · ' + b.textContent);
    $('base' + i).hidden = currentKeys[i] === defaults[i];
    $('base' + i).setAttribute('aria-label', t('keyReset') + ' · ' + t(label));
    b.disabled = c.disabled = $('base' + i).disabled = updating || !readyKeys;
  });
}
function validKey(key) {
  return (
    /^(?=.*(?:Ctrl|Alt)\+)(?:Ctrl\+)?(?:Alt\+)?(?:Shift\+)?(?:[A-Z0-9]|F(?:[1-9]|1[01]))$/.test(key) &&
    !/^(Alt\+F4|Ctrl\+[A-Z]|Ctrl\+Shift\+[123SZ])$/.test(key)
  );
}
async function updateKey(i, key, enabled) {
  if (updating || !readyKeys) return;
  recording = -1;
  reportPrefs();
  updating = true;
  showKeys();
  const old = bound[i] ? currentKeys[i] : '';
  try {
    if (!validKey(key) || currentKeys.some((other, j) => j !== i && other === key))
      throw 'hotkeyFailed';
    if (enabled || old) await invoke('shortcut', { index: i, key: enabled ? key : '' });
    try {
      localStorage.setItem('snap.key.' + i, JSON.stringify({ key, enabled }));
    } catch {
      if (enabled || old) await invoke('shortcut', { index: i, key: old });
      throw 'busyReset';
    }
    currentKeys[i] = key;
    bound[i] = enabled;
    failedKeys = false;
  } catch (e) {
    reportPrefs(e);
  } finally {
    updating = false;
    showKeys();
  }
}
async function restoreKeys() {
  for (let i = 0; i < 4; i++) {
    try {
      const entry = JSON.parse(localStorage.getItem('snap.key.' + i) || 'null');
      if (!entry || typeof entry.key !== 'string' || !validKey(entry.key)) continue;
      currentKeys[i] = entry.key;
      if (entry.enabled === true) {
        await invoke('shortcut', { index: i, key: entry.key });
        bound[i] = true;
      }
    } catch {
      failedKeys = true;
    }
  }
  readyKeys = true;
  showKeys();
  if (failedKeys) {
    status('hotkeyFailed', true);
    reportPrefs('hotkeyFailed');
  }
}
hotNames.forEach((_, i) => {
  $('key' + i).onchange = (e) => updateKey(i, currentKeys[i], e.target.checked);
  const b = $('bind' + i);
  b.onclick = () => {
    recording = recording === i ? -1 : i;
    showKeys();
  };
  b.onblur = () => {
    if (recording === i) {
      recording = -1;
      showKeys();
    }
  };
  $('base' + i).onclick = () => updateKey(i, defaults[i], bound[i]);
  b.onkeydown = (e) => {
    if (recording !== i || e.key === 'Tab') return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat || ['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
    if (e.key === 'Escape') {
      recording = -1;
      showKeys();
      return;
    }
    const key = e.code.replace(/^(Key|Digit)/, '');
    const combo = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', key]
      .filter(Boolean)
      .join('+');
    if (e.metaKey || !validKey(combo)) {
      reportPrefs('hotkeyFailed');
      return;
    }
    updateKey(i, combo, bound[i]);
  };
});
let afterMode = 'manual';
try {
  const choice = localStorage.getItem('snap.after');
  if (['save', 'stash'].includes(choice)) afterMode = choice;
} catch {}
$('after').value = afterMode;
$('after').onchange = () => {
  try {
    localStorage.setItem('snap.after', $('after').value);
    afterMode = $('after').value;
    reportPrefs();
  } catch {
    $('after').value = afterMode;
    reportPrefs('busyReset');
  }
  $('rawWarn').hidden = afterMode === 'manual';
};
let picking = false;
async function folders(kind = 'permanent', action = 'show') {
  if (picking) return;
  picking = true;
  const buttons = $('places').querySelectorAll('button');
  for (const b of buttons) b.disabled = true;
  try {
    const values = await invoke('locations', { kind, action });
    for (const [i, d] of ['permanent', 'temporary'].entries()) {
      const [path, custom] = values[i];
      $(d + 'Path').textContent = path || t('folderMissing');
      $(d + 'Path').title = path || '';
      $(d + 'Default').hidden = !custom;
    }
    if (action !== 'show') reportPrefs();
  } catch (e) {
    if (e !== 'cancelled') reportPrefs(e);
  } finally {
    picking = false;
    for (const b of buttons) b.disabled = false;
  }
}
for (const d of ['permanent', 'temporary']) {
  $(d + 'Choose').onclick = () => folders(d, 'choose');
  $(d + 'Default').onclick = () => folders(d, 'reset');
}
$('settings').onclick = () => {
  if (busy || draft || dialogOpen()) return;
  $('locale').value = pref;
  $('rawWarn').hidden = afterMode === 'manual';
  reportPrefs(failedKeys ? 'hotkeyFailed' : '');
  $('prefs').showModal();
  $('prefs').scrollTop = 0;
  showKeys();
  folders();
};
$('prefs').onclose = () => {
  recording = -1;
  $('settings').focus();
};
$('locale').onchange = () => {
  try {
    const next = $('locale').value;
    localStorage.setItem('snap.lang', next);
    pref = next;
    localize();
    refresh();
    help();
    showKeys();
    reportPrefs();
    if ($('opstatus').dataset.message) $('opstatus').textContent = t($('opstatus').dataset.message);
  } catch {
    reportPrefs('switchFailed');
    $('locale').value = pref;
  }
};
const minis = new Map();
let trayCount = 0,
  inTray = false;
function countCopies(count) {
  trayCount = count;
  $('count').textContent = count;
  $('count').hidden = !count;
}
async function remember(id) {
  inTray = true;
  const all = await invoke('tray_list');
  countCopies(all.length);
  const live = new Set(all.map((row) => row[0]));
  for (const key of minis.keys()) if (!live.has(key)) minis.delete(key);
  const tile = document.createElement('canvas');
  const k = Math.min(124 / canvas.width, 72 / canvas.height, 1);
  tile.width = Math.max(1, Math.round(canvas.width * k));
  tile.height = Math.max(1, Math.round(canvas.height * k));
  tile.getContext('2d').drawImage(canvas, 0, 0, tile.width, tile.height);
  minis.set(Number(id), {
    image: tile.toDataURL(),
    time: new Date().toLocaleTimeString(),
    dimensions: canvas.width + ' × ' + canvas.height,
  });
}
async function openCopy(id) {
  $('shelfDialog').close();
  await task(async () => {
    if (!(await discardOK())) {
      help();
      return;
    }
    const data = await invoke('tray_open', { id });
    await loadBlob(new Blob([data], { type: 'image/png' }), false);
    inTray = true;
    status('stashed');
  });
}
async function listCopies() {
  const items = await invoke('tray_list');
  countCopies(items.length);
  const list = $('copies');
  list.replaceChildren();
  $('stash').disabled = !source;
  $('erase').disabled = !items.length;
  if (!items.length) {
    list.textContent = t('noCopies');
    return;
  }
  for (const [id, bytes] of items) {
    const tile = minis.get(id);
    const b = document.createElement('button');
    if (tile) {
      const img = new Image();
      img.src = tile.image;
      img.alt = '';
      b.append(img);
    }
    const details = document.createElement('span');
    details.textContent = t('tempCopy') + ' ' + id + (tile ? '  ·  ' + tile.time : '');
    const sub = document.createElement('small');
    sub.textContent = (tile ? tile.dimensions + '  ·  ' : '') + Math.ceil(bytes / 1024) + ' KiB';
    details.append(sub);
    b.append(details);
    b.onclick = () => openCopy(id);
    list.append(b);
  }
}
$('shelf').onclick = async () => {
  if (dialogOpen() || busy || draft) return;
  try {
    await listCopies();
    $('shelfDialog').showModal();
  } catch (e) {
    warn(e);
  }
};
$('shelfDone').onclick = () => $('shelfDialog').close();
$('stash').onclick = () => {
  $('shelfDialog').close();
  send('stash');
};
$('erase').onclick = async () => {
  if (!(await confirmAction('eraseTitle', 'eraseBody', 'erase'))) return;
  try {
    await invoke('tray_clear');
    countCopies(0);
    minis.clear();
    if (inTray) {
      dirtyState(true);
      inTray = false;
    }
    await listCopies();
    help();
  } catch (e) {
    $('shelfDialog').close();
    warn(e);
  }
};
async function runCommand(index, target = 0) {
  if (dialogOpen()) {
    if (recording !== -1) reportPrefs('hotkeyFailed');
    return;
  }
  // Never apply a queued pin to a cancelled capture or to the previous canvas.
  if (pendingCapture) {
    if (index === 1) pendingCapture.pin = true;
    return;
  }
  if (busy || draft) return;
  if (index === 1) {
    if (source) await send('pin');
    else await shoot('region', 0, true);
    return;
  }
  if (index === 2 && !target) {
    if (!document.hasFocus()) await invoke('reveal').catch(warn);
    $('window').click();
    return;
  }
  await shoot(['region', null, 'active', 'screen'][index], target, index === 3);
}
api.event.listen('hot-trigger', ({ payload: [i, target] }) => {
  if (bound[i]) runCommand(i, target);
});
window.addEventListener('keydown', (e) => {
  if (
    e.repeat ||
    e.defaultPrevented ||
    e.metaKey ||
    e.isComposing ||
    dialogOpen() ||
    (!e.ctrlKey && !e.altKey)
  )
    return;
  const key = [
    e.ctrlKey && 'Ctrl',
    e.altKey && 'Alt',
    e.shiftKey && 'Shift',
    e.code.replace(/^(Key|Digit)/, ''),
  ]
    .filter(Boolean)
    .join('+');
  const i = currentKeys.indexOf(key);
  if (i === -1) return;
  e.preventDefault();
  if (!bound[i]) runCommand(i);
});
restoreKeys();
