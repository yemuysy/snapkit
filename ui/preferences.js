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
    b.disabled = c.disabled = $('base' + i).disabled = updating || !readyKeys || pausedShortcuts !== null;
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
      const raw = localStorage.getItem('snap.key.' + i);
      // The four Snipaste-style shortcuts are the product defaults. A first
      // run therefore binds them immediately, while a saved setting remains
      // authoritative on later runs. This is separate from tray residency
      // and login startup.
      const entry = raw === null ? { key: defaults[i], enabled: true } : JSON.parse(raw);
      if (!entry || typeof entry.key !== 'string' || !validKey(entry.key)) continue;
      currentKeys[i] = entry.key;
      if (entry.enabled === true) {
        await invoke('shortcut', { index: i, key: entry.key });
        bound[i] = true;
      }
      if (raw === null) {
        try {
          localStorage.setItem('snap.key.' + i, JSON.stringify({ key: entry.key, enabled: true }));
        } catch {
          // The runtime binding is still valid. The next start may restore the
          // same product defaults if local storage is unavailable.
        }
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
// A new capture replaces the current canvas without writing a file. The
// temporary shelf and permanent folder are explicit choices in Settings.
let afterMode = 'manual';
try {
  const choice = localStorage.getItem('snap.after');
  if (['manual', 'save', 'stash'].includes(choice)) afterMode = choice;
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
  syncRuntimePrefs();
};
$('prefs').onclose = () => {
  recording = -1;
  $('settings').focus();
};

let backgroundOn = false;
let loginState = 'off';
let runtimeBusy = false;
let pausedShortcuts = null;
let runtimeMessage = '';
const windowsRuntime = navigator.userAgent.includes('Windows');
const runtimeLanguage = () => document.documentElement.lang.startsWith('zh');
function runtimeNote(key = '') {
  runtimeMessage = key;
  const note = $('loginNote');
  if (!note) return;
  note.textContent = key ? t(key) : '';
  note.classList.toggle(
    'error',
    Boolean(
      key &&
        ['loginFailed', 'loginDisabled', 'loginConflict', 'loginNeedsBackground', 'trayFailed'].includes(
          key,
        ),
    ),
  );
}
function setRuntimeDisabled(disabled) {
  runtimeBusy = disabled;
  if ($('background')) $('background').disabled = disabled;
  if ($('login')) $('login').disabled = disabled || loginState === 'disabled';
}
function setLoginUI(state) {
  loginState = ['off', 'on', 'disabled', 'conflict'].includes(state) ? state : 'off';
  const toggle = $('login');
  if (!toggle) return;
  toggle.checked = loginState === 'on';
  toggle.disabled = runtimeBusy || loginState === 'disabled';
  if (loginState === 'disabled') runtimeNote('loginDisabled');
  else if (loginState === 'conflict') runtimeNote('loginConflict');
  else if (!runtimeBusy) runtimeNote('');
}
async function readLoginState() {
  if (!windowsRuntime || !api?.core?.invoke) return 'off';
  try {
    const state = await invoke('login_status');
    setLoginUI(state);
  } catch {
    setLoginUI('off');
    runtimeNote('loginFailed');
  }
  return loginState;
}
async function syncRuntimePrefs() {
  if (!windowsRuntime || !$('runtimePrefs')) return;
  $('background').checked = backgroundOn;
  setRuntimeDisabled(false);
  await readLoginState();
}
async function setBackground(enabled) {
  if (runtimeBusy || !windowsRuntime) return;
  setRuntimeDisabled(true);
  runtimeNote('');
  try {
    if (!enabled) {
      const state = await readLoginState();
      if (state === 'on') {
        $('background').checked = true;
        runtimeNote('loginNeedsBackground');
        return;
      }
    }
    const previous = backgroundOn;
    const result = await invoke('background', { enabled, zh: runtimeLanguage() });
    if (typeof result !== 'boolean') throw 'trayFailed';
    backgroundOn = result;
    $('background').checked = backgroundOn;
    try {
      localStorage.setItem('snap.background', backgroundOn ? 'on' : 'off');
    } catch {
      await invoke('background', { enabled: previous, zh: runtimeLanguage() }).catch(() => {});
      backgroundOn = previous;
      $('background').checked = backgroundOn;
      throw 'busyReset';
    }
  } catch (e) {
    $('background').checked = backgroundOn;
    runtimeNote(e === 'busyReset' ? 'busyReset' : 'trayFailed');
  } finally {
    setRuntimeDisabled(false);
    if ($('login')) $('login').disabled = loginState === 'disabled';
  }
}
async function setLogin(enabled) {
  if (runtimeBusy || !windowsRuntime) return;
  if (enabled && !backgroundOn) {
    $('login').checked = false;
    runtimeNote('loginNeedsBackground');
    return;
  }
  setRuntimeDisabled(true);
  runtimeNote('');
  try {
    const state = await invoke('set_login', { enabled });
    if (!['off', 'on', 'disabled', 'conflict'].includes(state)) throw 'loginFailed';
    setLoginUI(state);
    if (enabled && state !== 'on') {
      $('login').checked = false;
      runtimeNote(
        state === 'disabled' ? 'loginDisabled' : state === 'conflict' ? 'loginConflict' : 'loginFailed',
      );
    }
  } catch {
    setLoginUI(enabled ? 'off' : loginState);
    $('login').checked = loginState === 'on';
    runtimeNote('loginFailed');
  } finally {
    setRuntimeDisabled(false);
    if ($('login')) $('login').disabled = loginState === 'disabled';
  }
}
$('background').onchange = () => setBackground($('background').checked);
$('login').onchange = () => setLogin($('login').checked);
async function initBackground() {
  if (!windowsRuntime || !$('runtimePrefs')) {
    try {
      await invoke('startup_ready', { success: false, zh: runtimeLanguage() });
    } catch {}
    return;
  }
  let wanted = false;
  try {
    wanted = localStorage.getItem('snap.background') === 'on';
  } catch {}
  try {
    const result = await invoke('background', { enabled: wanted, zh: runtimeLanguage() });
    backgroundOn = result === true;
    if (backgroundOn !== wanted) {
      try {
        localStorage.setItem('snap.background', backgroundOn ? 'on' : 'off');
      } catch {}
    }
  } catch {
    backgroundOn = false;
  }
  $('background').checked = backgroundOn;
  await readLoginState();
  try {
    await invoke('startup_ready', { success: backgroundOn, zh: runtimeLanguage() });
  } catch {}
}
async function pauseShortcuts() {
  if (pausedShortcuts || runtimeBusy) return;
  setRuntimeDisabled(true);
  runtimeNote('');
  const active = currentKeys.map((key, i) => (bound[i] ? { i, key } : null)).filter(Boolean);
  const released = [];
  try {
    for (const entry of active) {
      await invoke('shortcut', { index: entry.i, key: '' });
      released.push(entry);
    }
    pausedShortcuts = active;
    for (const entry of active) bound[entry.i] = false;
    showKeys();
    await invoke('tray_paused', { paused: true });
  } catch {
    for (const entry of released)
      await invoke('shortcut', { index: entry.i, key: entry.key }).catch(() => {});
    for (const entry of active) bound[entry.i] = true;
    pausedShortcuts = null;
    runtimeNote('hotkeyFailed');
  } finally {
    setRuntimeDisabled(false);
    showKeys();
  }
}
async function resumeShortcuts() {
  if (!pausedShortcuts || runtimeBusy) return;
  setRuntimeDisabled(true);
  runtimeNote('');
  const active = pausedShortcuts;
  const rebound = [];
  try {
    for (const entry of active) {
      await invoke('shortcut', { index: entry.i, key: entry.key });
      rebound.push(entry);
    }
    for (const entry of active) bound[entry.i] = true;
    pausedShortcuts = null;
    await invoke('tray_paused', { paused: false });
  } catch {
    for (const entry of rebound) await invoke('shortcut', { index: entry.i, key: '' }).catch(() => {});
    for (const entry of active) bound[entry.i] = false;
    pausedShortcuts = active;
    runtimeNote('hotkeyFailed');
  } finally {
    setRuntimeDisabled(false);
    showKeys();
  }
}
api.event.listen('tray-command', ({ payload }) => {
  if (payload === 'region') runCommand(0);
  else if (payload === 'pin') runCommand(1);
  else if (payload === 'shelf') $('shelf').click();
  else if (payload === 'quit') (typeof requestExit === 'function' ? requestExit() : exit());
  else if (payload === 'settings') $('settings').click();
  else if (payload === 'pause') pauseShortcuts();
  else if (payload === 'resume') resumeShortcuts();
});
$('locale').onchange = () => {
  try {
    const next = $('locale').value;
    localStorage.setItem('snap.lang', next);
    pref = next;
    localize();
    refresh();
    help();
    showKeys();
    runtimeNote(runtimeMessage);
    reportPrefs();
    if ($('opstatus').dataset.message) $('opstatus').textContent = t($('opstatus').dataset.message);
  } catch {
    reportPrefs('switchFailed');
    $('locale').value = pref;
  }
};
const minis = new Map();
let trayCount = 0,
  inTray = false,
  latestId = null;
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
  latestId = all.length ? Number(all[0][0]) : null;
  $('latest').disabled = latestId === null;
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
  latestId = items.length ? Number(items[0][0]) : null;
  $('latest').disabled = latestId === null;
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
$('latest').onclick = () => {
  if (latestId === null) {
    status('quickEmpty', true);
    return;
  }
  openCopy(latestId).catch(warn);
};
$('stash').onclick = () => {
  $('shelfDialog').close();
  send('stash');
};
$('erase').onclick = async () => {
  if (!(await confirmAction('eraseTitle', 'eraseBody', 'erase'))) return;
  try {
    await invoke('tray_clear');
    countCopies(0);
    latestId = null;
    $('latest').disabled = true;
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
    else await shoot('region', 0, true, true);
    return;
  }
  // Global shortcuts and tray commands never reveal the editor. Ctrl+3 uses
  // the foreground window captured by the native hotkey thread, so it does
  // not open the window picker or steal focus.
  if (index === 2) {
    await shoot('active', target, false, true);
    return;
  }
  await shoot(['region', null, 'active', 'screen'][index], target, index === 3, true);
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
initBackground();
