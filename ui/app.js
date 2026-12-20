'use strict';
const $ = (id) => document.getElementById(id),
  api = window.__TAURI__,
  invoke = api.core.invoke;
const canvas = $('canvas'),
  ctx = canvas.getContext('2d', { alpha: true }),
  view = $('viewport');
let source = null,
  tool = 'arrow',
  ops = [],
  redo = [],
  draft = null,
  fit = true,
  dirty = false,
  busy = false;
let resultChanged = false,
  ocrRun = 0,
  notice = '',
  lastFocus = null;
const dialogOpen = () => !!document.querySelector('dialog[open]');
function form(id) {
  const d = $(id);
  lastFocus = document.activeElement;
  return new Promise((resolve) => {
    d.returnValue = '';
    d.addEventListener(
      'close',
      () => {
        if (lastFocus?.isConnected) lastFocus.focus({ preventScroll: true });
        resolve(d.returnValue === 'yes');
      },
      { once: true },
    );
    d.showModal();
  });
}
function confirmAction(question, detail, yes) {
  $('question').textContent = t(question);
  $('detail').textContent = t(detail);
  $('yes').textContent = t(yes);
  return form('ask');
}
function ask(text = false) {
  $('question').textContent = t(text ? 'changeText' : 'discardTitle');
  $('detail').textContent = t(text ? 'changeHint' : 'discardText');
  $('yes').textContent = t(text ? 'continue' : 'discard');
  return form('ask');
}
function status(key, err = false) {
  notice = key;
  const el = $('status');
  el.textContent = t(key);
  el.title = el.textContent;
  el.classList.toggle('error', err);
}
function warn(e) {
  const code = Object.hasOwn(labels, String(e)) ? String(e) : 'badImage';
  status(code, code !== 'cancelled');
}
function dirtyState(value) {
  dirty = value;
  invoke('mark', { dirty: dirty || resultChanged }).catch(() => status('busy', true));
}
function refresh() {
  $('empty').hidden = !!source;
  $('edit').hidden = !source;
  for (const id of [
    'region',
    'screen',
    'window',
    'open',
    'browse',
    'call',
    'save',
    'saveAs',
    'shelf',
    'reader',
    'settings',
    'copy',
    'pin',
    'ocr',
    'again',
    'reset',
  ])
    $(id).disabled = busy;
  $('undo').disabled = busy || !ops.length;
  $('redo').disabled = busy || !redo.length;
  $('copyText').disabled = !$('words').value;
  $('zoom').textContent = t(fit ? 'actual' : 'fit');
  $('zoom').setAttribute('aria-label', $('zoom').textContent);
  $('zoom').title = $('zoom').textContent;
  for (const b of $('tools').children) {
    b.setAttribute('aria-pressed', String(b.id === tool));
    b.disabled = busy;
  }
  $('weight').disabled = ['text', 'cover', 'crop'].includes(tool);
  $('ink').disabled = ['cover', 'crop'].includes(tool);
  $('pin').title = t('pinHint');
  $('region').title = t('captureHint');
  if (source) $('dimensions').textContent = canvas.width + ' × ' + canvas.height;
}
function help() {
  status(
    !source
      ? 'off'
      : tool === 'crop'
        ? 'cropHint'
        : tool === 'cover'
          ? 'redactHint'
          : tool === 'text'
            ? 'textHint'
            : 'editing',
  );
}
function layout() {
  if (!source) return;
  const gap = 48;
  const k = fit
    ? Math.min(
        Math.max(1, view.clientWidth - gap) / canvas.width,
        Math.max(1, view.clientHeight - gap) / canvas.height,
        1,
      )
    : 1;
  canvas.style.width = canvas.width * k + 'px';
  canvas.style.height = canvas.height * k + 'px';
}
new ResizeObserver(layout).observe(view);
function box(a, b) {
  const x = Math.min(a.x, b.x),
    y = Math.min(a.y, b.y);
  return { x, y, w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y) };
}
function stroke(o) {
  const { a, b, size, color, kind } = o,
    r = box(a, b);
  ctx.save();
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  ctx.lineWidth = size;
  ctx.strokeStyle = ctx.fillStyle = color;
  if (kind === 'pen') {
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    for (const p of o.path) ctx.lineTo(p.x, p.y);
    ctx.lineTo(b.x, b.y);
    ctx.stroke();
  } else if (kind === 'arrow') {
    const angle = Math.atan2(b.y - a.y, b.x - a.x);
    const len = Math.min(Math.hypot(a.x - b.x, a.y - b.y) * 0.55, Math.max(12, size * 4));
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.stroke();
    ctx.translate(b.x, b.y);
    ctx.rotate(angle);
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(-len, -len * 0.46);
    ctx.lineTo(-len, len * 0.46);
    ctx.closePath();
    ctx.fill();
  } else if (kind === 'box') {
    ctx.strokeRect(r.x, r.y, r.w, r.h);
  } else if (kind === 'cover') {
    ctx.fillStyle = '#000';
    ctx.fillRect(r.x, r.y, r.w, r.h);
  } else if (kind === 'text') {
    ctx.font = '600 ' + Math.max(14, size * 5) + 'px "Segoe UI",sans-serif';
    ctx.textBaseline = 'top';
    ctx.fillText(o.value, a.x, a.y);
  }
  ctx.restore();
}
function render() {
  if (!source) return;
  const frame = { x: 0, y: 0, w: source.width, h: source.height };
  for (const o of ops) if (o.kind === 'crop') Object.assign(frame, box(o.a, o.b));
  if (canvas.width !== frame.w || canvas.height !== frame.h) {
    canvas.width = frame.w;
    canvas.height = frame.h;
  }
  canvas.dataset.x = frame.x;
  canvas.dataset.y = frame.y;
  ctx.clearRect(0, 0, frame.w, frame.h);
  ctx.save();
  ctx.translate(-frame.x, -frame.y);
  ctx.drawImage(source, 0, 0);
  for (const o of ops) if (o.kind !== 'crop') stroke(o);
  if (draft) {
    if (draft.kind === 'crop') {
      const r = box(draft.a, draft.b);
      ctx.beginPath();
      ctx.rect(frame.x, frame.y, frame.w, frame.h);
      ctx.rect(r.x, r.y, r.w, r.h);
      ctx.fillStyle = '#0a132572';
      ctx.fill('evenodd');
      ctx.strokeStyle = '#fff';
      ctx.lineWidth = Math.max(1, draft.size / 2);
      ctx.strokeRect(r.x, r.y, r.w, r.h);
    } else stroke(draft);
  }
  ctx.restore();
  layout();
}
let raf = 0;
function queue() {
  if (!raf)
    raf = requestAnimationFrame(() => {
      raf = 0;
      render();
    });
}
function pos(e) {
  const r = canvas.getBoundingClientRect();
  return {
    x:
      Number(canvas.dataset.x) +
      Math.max(0, Math.min(canvas.width, Math.round(((e.clientX - r.left) * canvas.width) / r.width))),
    y:
      Number(canvas.dataset.y) +
      Math.max(
        0,
        Math.min(canvas.height, Math.round(((e.clientY - r.top) * canvas.height) / r.height)),
      ),
  };
}
function invalidate() {
  ocrRun++;
  $('opstatus').dataset.message = '';
  $('opstatus').textContent = '';
  $('words').value = '';
  resultChanged = false;
  $('panel').hidden = true;
}
async function allow() {
  if (!resultChanged) return true;
  if (!(await ask(true))) return false;
  invalidate();
  dirtyState(dirty);
  return true;
}
function commit(o) {
  ops.push(o);
  redo = [];
  invalidate();
  dirtyState(true);
  render();
  refresh();
  help();
}
canvas.onpointerdown = async (e) => {
  if (!source || busy || draft || !e.isPrimary || e.button !== 0) return;
  if (resultChanged) {
    if (await allow()) help();
    return;
  }
  if (ops.length >= 180) {
    status('limit', true);
    return;
  }
  const a = pos(e),
    size = Math.max(
      1,
      Math.round(Number($('weight').value) * Math.max(1, canvas.width / canvas.clientWidth)),
    );
  const o = { a, b: a, kind: tool, color: $('ink').value, size: Math.min(40, size), path: [] };
  if (tool === 'text') {
    $('phrase').value = '';
    if ((await form('write')) && $('phrase').value.trim()) {
      o.value = $('phrase').value;
      commit(o);
    }
    return;
  }
  canvas.setPointerCapture(e.pointerId);
  draft = o;
};
canvas.onpointermove = (e) => {
  if (!draft || !canvas.hasPointerCapture(e.pointerId)) return;
  draft.b = pos(e);
  if (draft.kind === 'pen' && draft.path.length < 4096) draft.path.push(draft.b);
  queue();
};
canvas.onpointerup = (e) => {
  if (!draft || !canvas.hasPointerCapture(e.pointerId)) return;
  const o = draft;
  draft = null;
  o.b = pos(e);
  canvas.releasePointerCapture(e.pointerId);
  const r = box(o.a, o.b);
  if (
    (['cover', 'crop', 'box'].includes(o.kind) && (!r.w || !r.h)) ||
    (!r.w && !r.h && !o.path.length)
  ) {
    render();
    return;
  }
  commit(o);
};
function stopDrag() {
  draft = null;
  render();
}
canvas.onpointercancel = stopDrag;
canvas.onlostpointercapture = () => {
  if (draft) stopDrag();
};
function chooseTool(id) {
  if (draft || busy) return;
  tool = id;
  refresh();
  help();
}
for (const btn of $('tools').children) btn.onclick = () => chooseTool(btn.id);
async function historyStep(from, to) {
  if (!from.length || busy || draft || !(await allow())) return;
  to.push(from.pop());
  invalidate();
  dirtyState(true);
  render();
  refresh();
  help();
}
$('undo').onclick = () => historyStep(ops, redo);
$('redo').onclick = () => historyStep(redo, ops);
$('zoom').onclick = () => {
  fit = !fit;
  layout();
  refresh();
};
$('skip').onclick = () => $('write').close('no');
function clearSource() {
  inTray = false;
  source?.close();
  source = null;
  ops = [];
  redo = [];
  draft = null;
  canvas.width = canvas.height = 1;
  fit = true;
  invalidate();
  dirtyState(false);
  refresh();
  help();
}
async function discardOK() {
  return (!dirty && !resultChanged) || (await ask());
}
$('reset').onclick = async () => {
  if (!busy && !draft && (await discardOK())) clearSource();
};
async function task(fn) {
  if (busy || draft || dialogOpen()) return;
  busy = true;
  refresh();
  status('working');
  try {
    return await fn();
  } catch (e) {
    warn(e);
  } finally {
    busy = false;
    refresh();
  }
}
async function loadBlob(b, created) {
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(b.type)) throw 'badImage';
  if (b.size > 150000000) throw 'tooLarge';
  const img = await createImageBitmap(b);
  if (img.width * img.height > 36000000 || Math.max(img.width, img.height) > 32767) {
    img.close();
    throw 'tooLarge';
  }
  clearSource();
  source = img;
  dirtyState(created);
  refresh();
  render();
  refresh();
  help();
}
async function openFile(file) {
  if (file)
    await task(async () => {
      if (!(await discardOK())) {
        help();
        return;
      }
      await loadBlob(file, false);
    });
}
$('open').onclick = $('browse').onclick = () => {
  $('source').value = '';
  $('source').click();
};
$('source').onchange = () => openFile($('source').files[0]);
window.addEventListener('dragover', (e) => {
  e.preventDefault();
  if (!busy && !dialogOpen()) status('dropHint');
});
window.addEventListener('dragleave', (e) => {
  if (!e.relatedTarget && !busy) help();
});
window.addEventListener('drop', (e) => {
  e.preventDefault();
  openFile(e.dataTransfer.files[0]);
});
async function pasteImage(transfer) {
  const file = transfer?.files?.[0] ||
    [...(transfer?.items || [])]
      .find((item) => item.kind === 'file' && item.type.startsWith('image/'))
      ?.getAsFile?.();
  await task(async () => {
    if (!(await discardOK())) {
      help();
      return;
    }
    if (file) {
      await loadBlob(file, true);
      return;
    }
    // WebView2 does not expose a CF_DIB written by SnapKit's Ctrl+C as a
    // DataTransfer file. Read that bounded native format and convert it to
    // PNG through the same validation path as a dropped image.
    const data = await invoke('clipboard_image');
    await loadBlob(new Blob([data], { type: 'image/png' }), true);
  });
}
window.addEventListener('paste', (e) => {
  if (dialogOpen() || e.target.matches('textarea,input')) return;
  e.preventDefault();
  pasteImage(e.clipboardData);
});
let pendingCapture = null;
async function shoot(mode, target = 0, pin = false, quiet = false) {
  if (pendingCapture || busy || draft || dialogOpen()) return false;
  const intent = { pin, quiet };
  pendingCapture = intent;
  try {
    const ok = await task(async () => {
      // A new capture is the next canvas. Like Snipaste, it replaces an
      // unsaved image without opening a discard dialog. Permanent saving and
      // the temporary shelf remain explicit choices after the capture.
      if (!quiet && (dirty || resultChanged) && !document.hasFocus()) await invoke('reveal');
      const data = await invoke('capture', { mode, target, quiet });
      await loadBlob(new Blob([data], { type: 'image/png' }), true);
      return true;
    });
    if (!ok) return false;
    // Quick captures stay on the current canvas only. Like Snipaste, a new
    // capture replaces the previous unsaved image without writing a file or
    // adding an implicit temporary copy. Use Ctrl+T or the shelf action when
    // a temporary copy is wanted.
    if (!quiet && afterMode !== 'manual' && !(await send(afterMode))) return false;
    if (intent.pin) return await send('pin');
    return true;
  } finally {
    pendingCapture = null;
  }
}
$('region').onclick = $('call').onclick = () => shoot('region');
$('screen').onclick = () => shoot('screen');
let revision = 0;
async function windowsList() {
  const turn = ++revision,
    list = $('targets');
  list.replaceChildren();
  list.textContent = t('working');
  $('refresh').disabled = true;
  try {
    const data = await invoke('targets');
    if (turn !== revision) return;
    list.textContent = data.length ? '' : t('emptyWindows');
    for (const [id, title] of data) {
      const b = document.createElement('button');
      b.textContent = title;
      b.onclick = () => {
        $('picker').close();
        shoot('window', id);
      };
      list.append(b);
    }
  } catch {
    list.textContent = t('captureFailed');
  } finally {
    if (turn === revision) $('refresh').disabled = false;
  }
}
$('window').onclick = () => {
  $('picker').showModal();
  windowsList();
};
$('abort').onclick = () => $('picker').close();
$('refresh').onclick = windowsList;
$('picker').onclose = () => {
  revision++;
  $('targets').replaceChildren();
};

async function send(op) {
  if (!source || !canvas.width || draft) return;
  if (op === 'ocr' && resultChanged && !(await allow())) return;
  return task(async () => {
    const token = ++ocrRun;
    if (op === 'ocr') {
      $('panel').hidden = false;
      $('words').value = '';
      $('words').readOnly = true;
      $('copyText').disabled = true;
      $('opstatus').className = '';
      $('opstatus').dataset.message = 'reading';
      $('opstatus').textContent = t('reading');
      status('reading');
    }
    try {
      const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
      if (!blob) throw 'badImage';
      if (token !== ocrRun) return;
      const data = await invoke('output', new Uint8Array(await blob.arrayBuffer()), {
        headers: { 'x-action': op, 'x-recognition': $('reader').value },
      });
      if (op === 'ocr') {
        if (token !== ocrRun) {
          help();
          return;
        }
        $('words').value = data;
        $('opstatus').dataset.message = data ? 'review' : 'noText';
        $('opstatus').textContent = t($('opstatus').dataset.message);
        $('words').readOnly = false;
        $('words').focus();
        status(data ? 'ready' : 'noText');
      } else {
        if (op === 'save' || op === 'saveAs') {
          inTray = false;
          dirtyState(false);
          status('saved');
          if (data) {
            $('status').textContent += ' · ' + data;
            $('status').title = data;
          }
        } else if (op === 'stash') {
          await remember(data);
          dirtyState(false);
          status('stashed');
        } else status(op === 'copy' ? 'copied' : 'pinned');
        return true;
      }
    } catch (e) {
      if (op === 'ocr' && token === ocrRun) {
        $('opstatus').className = 'error';
        $('opstatus').dataset.message = Object.hasOwn(labels, String(e)) ? e : 'ocrFailed';
        $('opstatus').textContent = t($('opstatus').dataset.message);
        $('words').readOnly = false;
      }
      throw e;
    }
  });
}
for (const id of ['save', 'saveAs', 'copy', 'pin']) $(id).onclick = () => send(id);
$('ocr').onclick = () => {
  if ($('panel').hidden && resultChanged) {
    $('panel').hidden = false;
    $('words').focus();
    status('keepText');
    return;
  }
  send('ocr');
};
$('again').onclick = () => send('ocr');
$('words').oninput = () => {
  resultChanged = true;
  dirtyState(dirty);
  refresh();
};
$('copyText').onclick = async () => {
  try {
    await navigator.clipboard.writeText($('words').value);
    status('textCopied');
    resultChanged = false;
    dirtyState(dirty);
  } catch {
    status('clipboardFailed', true);
  }
};
$('hideOcr').onclick = () => {
  if (busy && $('words').readOnly) {
    ocrRun++;
    status('waitStop');
  }
  $('panel').hidden = true;
  $('ocr').focus();
};
async function exit() {
  if (dialogOpen()) return;
  if (busy) {
    status('busy', true);
    return;
  }
  if (trayCount ? await confirmAction('quitTitle', 'quitBody', 'quit') : await discardOK())
    invoke('finish').catch(warn);
}
api.event.listen('ask-close', exit);
api.event.listen('clipboard-status', ({ payload }) => {
  if (payload === 'clipboardFailed') status('clipboardFailed', true);
});

window.addEventListener('keydown', (e) => {
  if (e.isComposing || dialogOpen() || e.altKey || e.repeat) return;
  if (e.key === 'Escape') {
    if (draft) stopDrag();
    else if (!$('panel').hidden) $('hideOcr').click();
    return;
  }
  if (e.ctrlKey && e.code === 'Comma') {
    e.preventDefault();
    $('settings').click();
    return;
  }
  if (e.target.matches('textarea,input,select')) return;
  if (e.ctrlKey && !e.shiftKey && e.code === 'KeyV') {
    e.preventDefault();
    pasteImage();
    return;
  }
  let action;
  if (e.ctrlKey) {
    if (!e.shiftKey && e.code === 'KeyT' && source) {
      e.preventDefault();
      send('stash');
      return;
    }
    if (e.shiftKey)
      action = { Digit1: 'region', Digit2: 'window', Digit3: 'screen', KeyS: 'saveAs', KeyZ: 'redo' }[
        e.code
      ];
    else
      action = {
        Comma: 'settings',
        KeyO: 'open',
        KeyZ: 'undo',
        KeyY: 'redo',
        KeyS: 'save',
        KeyC: 'copy',
        KeyP: 'pin',
        KeyE: 'ocr',
      }[e.code];
  } else
    action = { KeyX: 'crop', KeyP: 'pen', KeyA: 'arrow', KeyR: 'box', KeyT: 'text', KeyB: 'cover' }[
      e.code
    ];
  if (action && (source || ['open', 'region', 'screen', 'window', 'settings'].includes(action))) {
    e.preventDefault();
    if (!busy && !draft) $(action).click();
  }
});
refresh();
help();
