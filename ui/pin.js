'use strict';
const { core, event: events } = window.__TAURI__;
const call = (action) => core.invoke('pin_control', { action }).catch(fail);
function fail() {
  document.getElementById('err').textContent = t('pinFailed');
}
let last,
  seq = 0;
async function show() {
  const turn = ++seq;
  let ticket, url;
  try {
    ticket = await core.invoke('pin_ticket');
    const buf = await core.invoke('pin_data');
    if (seq !== turn) return;
    url = URL.createObjectURL(new Blob([buf], { type: 'image/png' }));
    const preview = new Image();
    preview.src = url;
    await preview.decode();
    if (seq !== turn) {
      URL.revokeObjectURL(url);
      return;
    }
    await core.invoke('pin_ready', { ticket, ok: true });
    const img = document.getElementById('shot');
    img.src = url;
    img.alt = t('pinTitle');
    document.getElementById('err').textContent = '';
    if (last) URL.revokeObjectURL(last);
    last = url;
  } catch {
    if (url) URL.revokeObjectURL(url);
    if (ticket !== undefined) await core.invoke('pin_ready', { ticket, ok: false }).catch(() => {});
    if (seq === turn) fail();
  }
}
for (const id of ['close', 'in', 'out']) document.getElementById(id).onclick = () => call(id);
document.addEventListener('mousedown', (e) => {
  if (e.button === 0 && !e.target.closest('button')) {
    e.preventDefault();
    call('drag');
  }
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') call('close');
  if (e.key === '+' || e.key === '=') call('in');
  if (e.key === '-') call('out');
});
let zoom = 0;
document.addEventListener(
  'wheel',
  (e) => {
    e.preventDefault();
    if (performance.now() - zoom > 85) {
      zoom = performance.now();
      call(e.deltaY > 0 ? 'out' : 'in');
    }
  },
  { passive: false },
);
events.listen('new-pin', show).then(show).catch(fail);
