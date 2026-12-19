# SnapKit

[简体中文](README.zh-CN.md) · [Download for Windows x64](https://github.com/yemuysy/snapkit/releases/latest) · [MIT](LICENSE)

Press **Ctrl+1**, drag a region, then press **Ctrl+2** to pin the result above your other apps. No clipboard or saved file is needed. Drag the pin to move it, use the wheel or plus and minus keys to zoom, and press Esc to dismiss it. The editor minimizes. Each new pin replaces the previous one.

![Annotating a route plan](docs/screenshots/en/editor.png)

## Get started

Verify the downloaded archive, extract the entire SnapKit folder and run `SnapKit.exe`. Keep the accompanying files together. Windows x64 and WebView2 are required. Use **Ctrl+,** or the top-right Settings button to follow your system language or choose Simplified Chinese or English.

| Default keys | Action |
|---|---|
| Ctrl+1 | Select a region. Cancel with Esc or a right click |
| Ctrl+2 | Pin the current image including edits. Start a selection if empty |
| Ctrl+3 | Capture the active app from outside SnapKit. In the editor, pick a window |
| Ctrl+4 | Capture the entire virtual desktop and pin it immediately |
| Ctrl+Shift+1 / 2 / 3 | In the editor, select a region, choose a window or capture all screens |
| Ctrl+O / Ctrl+V | Open or paste. You can also drop a PNG, JPEG or WebP |
| Ctrl+Z / Ctrl+Y | Undo or redo |
| Ctrl+E / Ctrl+C | Extract text or copy the image. In a text field Ctrl+C copies selected text |
| Ctrl+T / Ctrl+S / Ctrl+Shift+S | Keep a temporary copy, save or save as |

The four number shortcuts work in the editor. To use one from another app, check its box in Settings. Select a combination to change it. Choose another if already taken. Browsers may use these keys for tabs. Global shortcuts start disabled. SnapKit remembers your choices and releases shortcuts on exit. Closing the editor closes the pin, clears temporary copies and quits. No login item, clipboard monitoring or uploads.

![Capture options](docs/screenshots/en/overview.png)

## Storage and privacy

- By default each capture opens in the editor. **Temporary captures** last for the current session. Open the tray icon in the toolbar to review, reopen or clear them. Oldest copies expire first at 20 images or 256 MiB combined. SnapKit holds these files exclusively in `%TEMP%\SnapKit` by default. They expire when the app exits. Save important images separately.
- **Save** writes a flattened PNG with a unique name to the SnapKit folder under Windows Pictures. **Save as** chooses a one-time location. Existing files are never overwritten. Change or reset either folder in Settings for future writes. If a custom location disappears, use Save as.
- **After capture** can keep a temporary copy or automatically save the **original before redaction**. These options apply only to new captures. For sensitive work use the default and save after redaction. Your sync client may copy files placed in synced folders. Clearing temporary captures leaves saved files intact.
- Window capture reads visible pixels including overlaps. Protected content may be blank. Full screen includes all monitors. Images are limited to 36 megapixels. Reselect moved or missing windows.

![Shortcuts and storage folders](docs/screenshots/en/settings.png)

## Edit and read text

Use X to crop, P to draw, A for an arrow, R for a rectangle, T for text and B for solid redaction. Copy, pin, save and OCR use the flattened canvas. Earlier temporary copies and saved originals remain unchanged. OCR requires Windows language components. Choose the system language, Chinese or English. Crop if needed and check names, numbers and punctuation before copying. Dismissing OCR discards a pending result while Windows finishes processing it. Scrolling capture, recording and GIFs are outside this release.

![Editable text, simulated example](docs/screenshots/en/ocr.png)

All examples use synthetic images and simulated output. Windows recognition accuracy varies.

## Build and verify

Use stable Rust, Windows build tools, WebView2 and Node.js. Frontend assets are included.

```sh
node tests/strings.cjs
node scripts/ocr.cjs
cargo fmt --all --check
cargo test --locked --release --lib --bin SnapKit
cargo build --locked --release --bin SnapKit
```

Run `node tests/browser.cjs` with Playwright and Chromium in a disposable checkout. It uses simulated native commands, exercises both languages in wide and narrow light and dark windows, and regenerates the illustrations. Native tests use synthetic images and temporary directories. Verify your actual displays, scaling and global shortcuts before switching tools. Save your work and quit before upgrading. Keep the previous folder to roll back, then extract the complete replacement.

See [dependency notes](THIRD-PARTY.txt).
