// Offline browser tests. No real capture, file output, hotkey or clipboard.
const fs = require('node:fs'),
  path = require('node:path'),
  os = require('node:os'),
  assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');
const { chromium } = require(process.env.SNAP_QA || 'playwright');
const root = path.resolve(__dirname, '..'),
  snapshots = path.join(root, 'docs/screenshots');
const setup = () => {
  const events = {},
    calls = [],
    folders = [
      ['Pictures/SnapKit', false],
      ['Temp/SnapKit', false],
    ],
    store = new Map();
  let seq = 0;
  window.mock = { events, calls, fail: '', image: null };
  const make = async () => {
    const c = document.createElement('canvas');
    c.width = 1120;
    c.height = 662;
    const x = c.getContext('2d');
    x.fillStyle = '#f5f6fa';
    x.fillRect(0, 0, 1120, 662);
    const bg = x.createLinearGradient(0, 0, 1120, 360);
    bg.addColorStop(0, '#162952');
    bg.addColorStop(1, '#2464ae');
    x.fillStyle = bg;
    x.fillRect(0, 0, 1120, 200);
    x.fillStyle = '#a7d2fc';
    x.font = '600 21px Segoe UI';
    x.fillText('FIELD NOTES    /    08', 62, 62);
    x.fillStyle = 'white';
    x.font = '600 52px Segoe UI';
    x.fillText('Coastal trail', 60, 135);
    x.strokeStyle = '#83d8ed';
    x.lineWidth = 4;
    x.beginPath();
    x.moveTo(550, 200);
    x.lineTo(740, 44);
    x.lineTo(845, 130);
    x.lineTo(925, 80);
    x.lineTo(1100, 200);
    x.stroke();
    x.fillStyle = '#e9fbff';
    x.beginPath();
    x.arc(965, 51, 18, 0, Math.PI * 2);
    x.fill();
    x.fillStyle = '#202c44';
    x.font = '600 36px Segoe UI';
    x.fillText('Route plan', 62, 280);
    for (const [i, line] of [
      '08:30    Meet at the north gate',
      '09:15    Walk to the lighthouse',
      '12:00    Lunch at the lookout',
      '14:30    Return by the coast',
    ].entries()) {
      x.fillStyle = '#243e64';
      x.font = '30px Segoe UI';
      x.fillText(line, 62, 355 + 76 * i);
      x.fillStyle = '#dce3f2';
      x.fillRect(62, 382 + 76 * i, 985, 2);
    }
    window.mock.image = await (await new Promise((r) => c.toBlob(r))).arrayBuffer();
    return window.mock.image;
  };
  window.__TAURI__ = {
    event: {
      listen: async (n, f) => {
        events[n] = f;
      },
    },
    core: {
      invoke: async (n, obj, opts) => {
        const action = opts?.headers?.['x-action'];
        calls.push([n, action || obj?.mode || obj?.action]);
        if (window.mock.fail === n) throw 'captureFailed';
        if (n === 'locations') {
          const i = Number(obj.kind === 'temporary');
          if (obj.action === 'choose')
            folders[i] = ['E:/Local/' + '长路径/'.repeat(12) + 'SnapKit', true];
          if (obj.action === 'reset') folders[i] = [i ? 'Temp/SnapKit' : 'Pictures/SnapKit', false];
          return folders;
        }
        if (n === 'tray_list')
          return Array.from(store.entries())
            .reverse()
            .map(([id, bytes]) => [id, bytes.byteLength]);
        if (n === 'tray_clear') return store.clear();
        if (n === 'tray_open') return store.get(obj.id);
        if (n === 'shortcut' && obj.key === 'Ctrl+Alt+H') throw 'hotkeyFailed';
        if (n === 'targets')
          return [
            [36, 'Route planner'],
            [40, '<img src=x>'],
          ];
        if (n === 'capture' && mock.stall)
          await new Promise((resolve) => {
            mock.resume = resolve;
          });
        if (n === 'pin_ticket') return 1;
        if (n === 'capture' || n === 'pin_data') return make();
        if (n === 'output') {
          const blob = new Blob([obj], { type: 'image/png' });
          const img = await createImageBitmap(blob),
            c = document.createElement('canvas');
          c.width = img.width;
          c.height = img.height;
          let x = c.getContext('2d');
          x.drawImage(img, 0, 0);
          mock.pixel = Array.from(
            x.getImageData(Math.floor(c.width * 0.5), Math.floor(c.height * 0.5), 1, 1).data,
          );
          mock.size = [img.width, img.height];
          img.close();
          if (action === 'stash') {
            store.set(++seq, obj);
            return String(seq);
          }
          if (action === 'save' || action === 'saveAs') return 'Pictures/SnapKit/example.png';
          if (action === 'ocr')
            return 'Coastal trail\nRoute plan\n\n08:30  Meet at the north gate\n09:15  Walk to the lighthouse\n12:00  Lunch at the lookout\n14:30  Return by the coast';
        }
      },
    },
  };
};
async function smoke(launch, lang, width, height, dark) {
  const b = await launch.newContext({
    offline: true,
    locale: lang,
    viewport: { width, height },
    colorScheme: dark ? 'dark' : 'light',
    deviceScaleFactor: width > 800 ? 1.25 : 1,
  });
  try {
    await b.addInitScript(setup);
    const p = await b.newPage(),
      errors = [];
    p.setDefaultTimeout(3500);
    p.on('pageerror', (err) => errors.push(err.message));
    const url = pathToFileURL(path.join(root, 'ui/index.html')).href;
    const click = (id) => p.locator('#' + id).click();
    const send = async (id) => {
      await click(id);
      await p.waitForFunction(() => !busy);
    };
    const picture = async (n) => {
      if (width > 800) {
        const dir = path.join(snapshots, lang);
        fs.mkdirSync(dir, { recursive: true });
        await p.screenshot({ path: path.join(dir, n + '.png') });
      }
    };
    const layout = async () =>
      assert.deepEqual(
        await p.evaluate(() =>
          [...document.querySelectorAll('header,main,.toolbar,footer,dialog[open],aside')]
            .filter((e) => e.clientWidth && e.scrollWidth > e.clientWidth + 1)
            .map((e) => e.nodeName),
        ),
        [],
      );
    const drag = async (mode, x1, y1, x2, y2) => {
      await click(mode);
      let { x, y, width, height } = await p.locator('canvas').boundingBox();
      await p.mouse.move(x + x1 * width, y + y1 * height);
      await p.mouse.down();
      await p.mouse.move(x + x2 * width, y + y2 * height, { steps: 4 });
      await p.mouse.up();
    };
    await p.goto(url);
    await p.waitForFunction(() => !!window.__TAURI__ && typeof refresh === 'function');
    await layout();
    await picture('overview');
    await p.keyboard.press('Control+,');
    await p.waitForSelector('#prefs[open]');
    await layout();
    await p.locator('#locale').selectOption(lang === 'zh-CN' ? 'en' : 'zh-CN');
    await p.keyboard.press('Escape');
    await p.reload();
    assert.equal(await p.locator('html').getAttribute('lang'), lang === 'zh-CN' ? 'en' : 'zh-CN');
    await click('settings');
    await p.locator('#locale').selectOption(lang);
    await picture('settings');
    assert.equal(await p.locator('#after').inputValue(), 'manual');
    assert.equal(await p.locator('#bindings input:checked').count(), 0);
    await click('temporaryChoose');
    await layout();
    assert.match(await p.locator('#temporaryPath').textContent(), /Local/);
    assert.equal(await p.locator('#permanentPath').textContent(), 'Pictures/SnapKit');
    await click('temporaryDefault');
    await click('permanentChoose');
    await layout();
    await click('permanentDefault');
    await click('bind1');
    await p.keyboard.press('Control+Alt+G');
    assert.equal(await p.locator('#bind1').textContent(), 'Ctrl+Alt+G');
    await click('key1');
    await click('bind1');
    await p.keyboard.press('Control+Alt+H');
    assert.ok(await p.locator('#perror').textContent());
    assert.equal(await p.locator('#bind1').textContent(), 'Ctrl+Alt+G');
    assert.ok(await p.locator('#key1').isChecked());
    await click('bind0');
    await p.keyboard.press('Control+Alt+G');
    assert.ok(await p.locator('#perror').textContent());
    await click('key1');
    await layout();
    await p.keyboard.press('Escape');
    await p.reload();
    await click('settings');
    assert.equal(await p.locator('#bind1').textContent(), 'Ctrl+Alt+G');
    await click('base1');
    for (let i = 0; i < 4; i++)
      assert.equal(await p.locator('#bind' + i).textContent(), 'Ctrl+' + (i + 1));
    await p.keyboard.press('Escape');
    await p.evaluate(() => (mock.stall = true));
    await p.keyboard.press('Control+1');
    await p.waitForFunction(() => !!mock.resume);
    await p.keyboard.press('Control+2');
    await p.evaluate(() => {
      mock.stall = false;
      mock.resume();
    });
    await p.waitForFunction(() => !busy && mock.calls.some(([n, a]) => n === 'output' && a === 'pin'));
    // Global captures are unsaved canvas replacements. They must not create
    // an implicit temporary file or consume the session shelf budget.
    assert.equal(
      await p.evaluate(() => mock.calls.filter(([n, a]) => n === 'output' && a === 'stash').length),
      0,
    );
    assert.equal(await p.evaluate(() => trayCount), 0);
    await send('save');
    await p.keyboard.press('Control+3');
    await p.waitForSelector('#picker[open]');
    await click('abort');
    await p.keyboard.press('Control+4');
    await p.waitForFunction(() => !busy && mock.calls.filter(([n, a]) => a === 'pin').length === 2);
    assert.ok(await p.evaluate(() => mock.calls.some(([n, a]) => n === 'capture' && a === 'screen')));
    assert.equal(
      await p.evaluate(() => mock.calls.filter(([n, a]) => n === 'output' && a === 'stash').length),
      0,
    );
    await send('save');
    await click('reset');
    await p.evaluate(() => {
      afterMode = 'save';
      mock.fail = 'output';
    });
    await p.keyboard.press('Control+4');
    await p.waitForFunction(() => !busy && !pendingCapture && dirty);
    assert.ok(await p.locator('#status.error').isVisible());
    assert.equal(await p.evaluate(() => mock.calls.filter(([, a]) => a === 'pin').length), 2);
    await p.evaluate(() => {
      afterMode = 'manual';
      mock.fail = '';
    });
    await send('save');
    await click('reset');
    await p.evaluate(() => {
      mock.fail = 'capture';
    });
    await send('screen');
    assert.ok(await p.locator('#status.error').isVisible());
    await p.evaluate(() => (mock.fail = ''));
    await click('window');
    await p.waitForSelector('#targets button');
    assert.equal(await p.locator('#targets img').count(), 0);
    await p.locator('#targets button').first().click();
    await p.waitForFunction(() => !busy && !!source);
    await layout();
    await drag('box', 0.04, 0.548, 0.51, 0.665);
    await drag('arrow', 0.735, 0.43, 0.54, 0.59);
    await picture('editor');
    await send('ocr');
    assert.ok((await p.locator('#words').inputValue()).includes('Coastal'));
    await layout();
    await picture('ocr');
    assert.ok((await p.locator('#opstatus').textContent()).length > 0);
    await p.locator('#words').fill('KEEP 0123');
    await click('hideOcr');
    await click('ocr');
    assert.equal(await p.locator('#words').inputValue(), 'KEEP 0123');
    await click('again');
    await click('yes');
    await p.waitForFunction(() => !busy);
    await click('hideOcr');
    await drag('cover', 0.39, 0.39, 0.65, 0.65);
    await send('copy');
    assert.deepEqual(await p.evaluate(() => mock.pixel), [0, 0, 0, 255]);
    await send('pin');
    await send('ocr');
    assert.deepEqual(await p.evaluate(() => mock.pixel), [0, 0, 0, 255]);
    await click('hideOcr');
    await drag('crop', 0.1, 0.1, 0.9, 0.9);
    await send('save');
    const sizes = await p.evaluate(() => mock.size);
    assert.ok(sizes[0] < 1120 && sizes[1] < 662);
    await click('undo');
    assert.equal(await p.locator('canvas').getAttribute('width'), '1120');
    await click('redo');
    await click('reset');
    await p.waitForSelector('#ask[open]');
    await p.keyboard.press('Escape');
    assert.ok(await p.locator('canvas').isVisible());
    await click('reset');
    await click('yes');
    await p.waitForSelector('#empty');
    await send('region');
    await p.waitForSelector('#edit');
    assert.equal(
      await p.evaluate(() => mock.calls.some(([n, param]) => n === 'capture' && param === 'region')),
      true,
    );
    await click('saveAs');
    await p.waitForFunction(() => !busy);
    assert.ok(await p.evaluate(() => mock.calls.some(([n, p]) => n === 'output' && p === 'saveAs')));
    await click('shelf');
    await click('stash');
    await p.waitForFunction(() => !busy && trayCount === 1);
    await click('reset');
    await click('shelf');
    await p.locator('#copies button').first().click();
    await p.waitForFunction(() => !!source && !busy);
    await click('save');
    await p.waitForFunction(() => !busy);
    await click('settings');
    await p.locator('#after').selectOption('stash');
    assert.ok(await p.locator('#rawWarn').isVisible());
    await p.keyboard.press('Escape');
    await send('screen');
    assert.equal(await p.evaluate(() => trayCount), 2);
    await p.evaluate(() => {
      void mock.events['ask-close']();
    });
    await p.waitForSelector('#ask[open]');
    await p.keyboard.press('Escape');
    await click('shelf');
    await layout();
    await click('erase');
    await p.keyboard.press('Escape');
    assert.equal(await p.locator('#copies button').count(), 2);
    await click('erase');
    await click('yes');
    await p.waitForFunction(() => trayCount === 0);
    await click('shelfDone');
    await p.goto(pathToFileURL(path.join(root, 'ui/pin.html')).href);
    await p.waitForFunction(() => document.getElementById('shot').naturalWidth === 1120);
    await click('in');
    await p.keyboard.press('Escape');
    assert.deepEqual(await p.evaluate(() => mock.calls.slice(-2)), [
      ['pin_control', 'in'],
      ['pin_control', 'close'],
    ]);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ lang, width, height, dark, ok: true }));
  } finally {
    await b.close();
  }
}
(async () => {
  const cfg = { headless: true, args: ['--disable-background-networking', '--no-first-run'] };
  if (process.env.SNAP_CHROME) cfg.executablePath = process.env.SNAP_CHROME;
  const browser = await chromium.launch(cfg);
  try {
    for (const lang of ['zh-CN', 'en'])
      for (const [w, h, d] of [
        [1040, 688, lang === 'en'],
        [628, 478, lang !== 'en'],
      ])
        await smoke(browser, lang, w, h, d);
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
