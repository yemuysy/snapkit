'use strict';
const labels = {
  fullPin: ['全屏贴图', 'Pin full screen'],
  localKeys: [
    '编辑器内可直接使用。勾选后可在其他应用中使用，会占用相同的快捷键。点击组合键改键。',
    'Available in the editor. Check to use across apps, overriding matching shortcuts. Select a key to reassign it.',
  ],
  off: [
    '仅在你操作时截图。可在设置中选择截图后的操作。',
    'Capture on demand. Choose what happens next in Settings.',
  ],
  fileOptions: ['更多保存选项', 'More save options'],
  fileName: ['文件名', 'Filename'],
  keepText: ['已保留编辑的识别文字。', 'Edited text preserved.'],
  busyReset: ['无法保存偏好，请重试。', 'Could not save preferences. Try again.'],
  review: ['请核对人名、数字和标点。', 'Check names, numbers and punctuation.'],
  hotInfo: [
    '窗口截图会包含遮挡部分。贴图使用当前图片，没有图片时先选区。全屏贴图会立即置顶。',
    'Window captures include overlapping content. Pin uses the current image or asks for a region. Pin full screen captures and pins in one step.',
  ],
  keyReset: ['还原此项', 'Reset shortcut'],
  pinCurrent: ['贴图', 'Pin image'],
  active: ['当前应用窗口', 'Active window'],
  record: ['按组合键…', 'Press keys…'],
  whereHint: [
    '更改目录仅影响之后的操作。临时截图在退出时清除。',
    'Folder changes affect future copies. Temporary captures expire when you quit.',
  ],
  autoHint: [
    '会保存未打码的原始截图。只影响新截图，不处理粘贴或打开的图片。',
    'Saves the original before redaction. Applies only to new captures, not pasted or opened images.',
  ],
  autoSave: ['自动保存原图', 'Save original to folder'],
  autoStash: ['自动暂存原图', 'Keep a temporary copy'],
  manual: ['仅在编辑器打开', 'Open in editor only'],
  afterCapture: ['截图后', 'After capture'],
  useDefault: ['恢复默认', 'Use default'],
  choose: ['更改…', 'Change…'],
  temporary: ['临时存储位置', 'Temporary folder'],
  permanent: ['默认保存位置', 'Save folder'],
  location: ['存储', 'Storage'],
  prefsFailed: [
    '无法访问存储设置。请检查配置目录权限或使用另存为。',
    'Storage settings unavailable. Check permissions or use Save as.',
  ],
  folderMissing: [
    '目录不可用。请在设置中重新选择，或使用另存为。',
    'Folder unavailable. Choose another in Settings or use Save as.',
  ],
  tempMissing: ['该临时截图已过期。', 'This temporary capture has expired.'],
  tempFailed: [
    '暂存失败。请检查临时目录和可用空间。',
    'Could not keep a copy. Check the temporary folder and available space.',
  ],
  tempCopy: ['暂存图', 'Capture'],
  quit: ['退出并清除', 'Quit and clear'],
  quitBody: [
    '所有临时截图、未保存的编辑和未复制的文字都会丢失。要保留图片，请先保存。',
    'All temporary captures, unsaved edits and uncopied text will be lost. Save any images you want to keep.',
  ],
  quitTitle: ['退出 SnapKit？', 'Quit SnapKit?'],
  eraseBody: [
    '此操作无法撤销。当前画布和已保存的文件会保留。',
    'This can’t be undone. Your canvas and saved files will remain.',
  ],
  eraseTitle: ['清空本次运行的所有临时截图？', 'Clear all temporary captures from this session?'],
  erase: ['清空暂存', 'Clear temporary copies'],
  noCopies: ['暂无临时截图', 'No temporary captures'],
  tempHelp: [
    '只保留本次运行中最近 20 张，合计最多 256 MiB。超过上限时移除最早的图片。请在退出前保存需要保留的图片。',
    'Keep up to 20 images or 256 MiB this session. Oldest copies expire first. Save anything you need before quitting.',
  ],
  stashed: ['图片已暂存，退出时清除。', 'Temporary copy saved until you quit.'],
  stash: ['暂存当前图片', 'Keep a temporary copy'],
  shelf: ['临时截图', 'Temporary captures'],
  saveAs: ['另存为…', 'Save as…'],
  area: ['选区截图', 'Region'],
  window: ['窗口截图', 'Window'],
  screen: ['全屏截图', 'Full screen'],
  open: ['打开图片', 'Open image'],
  settings: ['设置…', 'Settings…'],
  captureNow: ['截取选区', 'Capture region'],
  captureHint: ['在桌面拖动选择区域，按 Esc 取消。', 'Drag to select an area. Press Esc to cancel.'],
  intro: ['截取画面，标出重点', 'Capture what matters'],
  hint: ['也可以拖入图片，或按 Ctrl+V 粘贴。', 'Drop an image here or press Ctrl+V to paste.'],
  paste: ['粘贴图片', 'Paste image'],
  openHint: ['选择 PNG、JPEG 或 WebP', 'Choose a PNG, JPEG or WebP image'],
  current: ['当前图像', 'Current image'],
  undo: ['撤销', 'Undo'],
  redo: ['重做', 'Redo'],
  pen: ['画笔', 'Pen'],
  arrow: ['箭头', 'Arrow'],
  box: ['矩形', 'Rectangle'],
  cover: ['实色遮盖', 'Redact'],
  crop: ['裁剪', 'Crop'],
  text: ['文字', 'Text'],
  color: ['标注颜色', 'Color'],
  width: ['线条粗细', 'Stroke width'],
  tools: ['编辑工具', 'Editing tools'],
  thin: ['细', 'Thin'],
  mid: ['中', 'Medium'],
  thick: ['粗', 'Thick'],
  fit: ['适合窗口', 'Fit'],
  actual: ['原始尺寸', 'Actual size'],
  pin: ['贴图', 'Pin'],
  pinHint: ['贴到屏幕最前，最小化编辑器并替换上一张贴图', 'Pin above other windows, minimize the editor and replace the last pin'],
  ocr: ['提取文字', 'OCR'],
  copy: ['复制图片', 'Copy image'],
  save: ['保存', 'Save'],
  reset: ['关闭图片', 'Close image'],
  start: ['截图', 'Capture'],
  done: ['完成', 'Done'],
  close: ['关闭', 'Close'],
  cancel: ['取消', 'Cancel'],
  continue: ['继续', 'Continue'],
  discard: ['舍弃', 'Discard'],
  discardTitle: ['舍弃未保存的内容？', 'Discard unsaved changes?'],
  discardText: [
    '未保存的图片和未复制的识别文字将丢失。',
    'Unsaved images and uncopied text will be lost.',
  ],
  windowTitle: ['选择可见窗口', 'Choose a visible window'],
  windowHelp: [
    '只截取可见的屏幕区域。其他窗口遮挡的内容也会出现在截图中。',
    'Captures visible pixels. Overlapping windows will appear in the image.',
  ],
  emptyWindows: ['没有找到其他可见窗口。', 'No other visible windows found.'],
  refresh: ['刷新', 'Refresh'],
  ready: ['就绪', 'Ready'],
  saved: ['已保存 PNG', 'PNG saved'],
  copied: ['图片已复制', 'Image copied'],
  pinned: [
    '已置顶贴图。拖动移动，滚轮缩放，Esc 关闭。',
    'Pinned. Drag to move, scroll to zoom, Esc to close.',
  ],
  pasteHint: ['按 Ctrl+V 粘贴剪贴板中的图片。', 'Press Ctrl+V to paste an image.'],
  localOcr: ['本地文字识别', 'Extract text'],
  recognize: ['识别', 'Recognize'],
  again: ['重新识别', 'Try again'],
  copyText: ['复制文字', 'Copy text'],
  textCopied: ['文字已复制', 'Text copied'],
  noText: [
    '未识别到文字。请尝试裁剪或切换识别语言。',
    'No text found. Try cropping or changing the language.',
  ],
  recognized: ['识别结果，可编辑', 'Recognized text, editable'],
  recognition: ['识别语言', 'Recognition language'],
  system: ['跟随系统', 'System default'],
  zh: ['简体中文', 'Simplified Chinese'],
  en: ['英语', 'English'],
  eng: ['English', 'English'],
  settingsTitle: ['SnapKit 设置', 'SnapKit Settings'],
  general: ['通用', 'General'],
  backgroundTitle: ['后台与登录', 'Background and login'],
  background: ['关闭主窗口后留在托盘', 'Keep running in the tray after closing the main window'],
  backgroundHint: [
    '保留快捷键、贴图和临时收纳。关闭托盘菜单中的完全退出才会停止。',
    'Keeps shortcuts, pins and temporary captures available. Use Quit from the tray to stop completely.',
  ],
  backgroundOn: ['已启用后台运行', 'Running in the tray'],
  backgroundOff: ['后台运行已关闭', 'Tray mode is off'],
  login: ['登录时启动', 'Start at login'],
  loginHint: [
    '仅在后台运行开启后可用，首次启用会在登录后静默恢复快捷键。',
    'Available only with tray mode. When enabled, shortcuts resume quietly after you sign in.',
  ],
  loginNeedsBackground: [
    '请先开启后台运行，再启用登录时启动。',
    'Turn on tray mode before enabling Start at login.',
  ],
  loginDisabled: [
    'Windows 已禁用此应用的登录启动，请在系统设置中恢复。',
    'Windows disabled this app’s startup. Re-enable it in Windows Settings.',
  ],
  loginConflict: [
    '登录启动与其他登记冲突，未修改其他应用。',
    'Startup conflicts with another registration. No other app was changed.',
  ],
  loginFailed: ['无法更新登录启动设置。', 'Could not update the startup setting.'],
  trayPaused: ['快捷键已暂停', 'Shortcuts paused'],
  trayResumed: ['快捷键已恢复', 'Shortcuts resumed'],
  trayFailed: ['无法更新后台运行设置。', 'Could not update tray mode.'],
  quickSaved: ['截图已自动保存。', 'Capture saved automatically.'],
  quickStashed: ['截图已自动暂存，退出时清除。', 'Capture kept temporarily and cleared when you quit.'],
  quickFailed: [
    '自动保存失败，原图仍保留在当前会话中。',
    'Automatic saving failed. The original remains in this session.',
  ],
  quickEmpty: ['最近截图不可用。', 'The latest capture is unavailable.'],
  latest: ['最近截图', 'Latest capture'],
  pauseShortcuts: ['暂停快捷键', 'Pause shortcuts'],
  resumeShortcuts: ['恢复快捷键', 'Resume shortcuts'],
  language: ['语言', 'Language'],
  keyboard: ['全局快捷键', 'Global shortcuts'],
  shortcut: ['本次运行使用 Ctrl+Shift+F8 截取选区', 'Use Ctrl+Shift+F8 for regions this session'],
  hotHint: [
    '用 Ctrl 配合数字，或 Ctrl、Alt 配合字母、数字或 F1–F11，可加 Shift。退出自动释放。',
    'Use Ctrl with a number, or Ctrl or Alt combinations with letters, numbers or F1–F11. Shift is optional. Quit to release.',
  ],
  storage: [
    '本机处理。关窗会关闭贴图并退出。',
    'Processed locally. Closing the app also closes the pin.',
  ],
  version: ['版本', 'Version'],
  switchFailed: [
    '无法保存语言，已保留原设置。',
    'Could not save the language. Previous preference kept.',
  ],
  hotkeyFailed: [
    '组合键无效、重复或已被占用，请换一个。',
    'Unavailable, duplicate or invalid shortcut. Try another.',
  ],
  captureFailed: [
    '截图失败。请确认屏幕可用后重试。',
    'Capture failed. Check that the display is available.',
  ],
  windowGone: [
    '窗口已移动、最小化或关闭。请重新选择。',
    'The window moved, was minimized or closed. Choose again.',
  ],
  tooLarge: ['图像过大，请缩小到 3600 万像素以内。', 'Image too large. Use at most 36 megapixels.'],
  clipboardFailed: ['无法访问剪贴板，请重试。', 'Clipboard unavailable. Try again.'],
  ocrFailed: [
    '文字识别失败，请重试或检查 Windows 语言包。',
    'OCR failed. Check the Windows language pack or retry.',
  ],
  ocrSize: ['超出系统识别尺寸，请先裁剪。', 'Image exceeds the OCR size limit. Crop it first.'],
  ocrUnavailable: [
    '缺少对应的 Windows OCR 语言包。请切换识别语言。',
    'This Windows OCR language pack is unavailable. Choose another language.',
  ],
  pinFailed: ['无法打开贴图，请重试。', 'Could not pin this image. Try again.'],
  exists: ['同名文件已存在，请换一个文件名。', 'File already exists. Choose another name.'],
  busy: ['请等待当前操作完成。', 'Wait for the current operation.'],
  pngOnly: ['请保存为 .png 文件。', 'Save with a .png extension.'],
  saveFailed: [
    '保存失败，请检查位置和可用空间。',
    'Save failed. Check the destination and free space.',
  ],
  badImage: [
    '无法读取图片。请选用有效的 PNG、JPEG 或 WebP。',
    'Cannot open this image. Choose a valid PNG, JPEG or WebP.',
  ],
  cancelled: ['已取消', 'Cancelled'],
  limit: ['标注已达上限，请先保存图片。', 'Annotation limit reached. Save the image first.'],
  addText: ['添加文字', 'Add text'],
  apply: ['添加', 'Add'],
  editing: ['在图片上拖动进行标注', 'Drag on the image to draw'],
  cropHint: ['拖动裁剪，Ctrl+Z 可撤销。', 'Drag to crop. Ctrl+Z to undo.'],
  redactHint: [
    '拖动遮盖。复制、贴图、保存和 OCR 使用遮盖后的画面。',
    'Drag to redact. Copy, pin, save and OCR use only the visible result.',
  ],
  textHint: ['点击图片放置文字', 'Click the image to add text'],
  reading: ['正在识别文字…', 'Recognizing text…'],
  working: ['正在处理…', 'Working…'],
  zoomIn: ['放大', 'Zoom in'],
  zoomOut: ['缩小', 'Zoom out'],
  about: ['关于', 'About'],
  offline: ['本地处理', 'On device'],
  noPermission: [
    '没有可粘贴的图片。请复制图片后再按 Ctrl+V。',
    'No image available. Copy an image and press Ctrl+V.',
  ],
  imageLabel: ['截图画布', 'Image canvas'],
  pinTitle: ['置顶贴图', 'Pinned image'],
  dragPin: ['拖动贴图', 'Move pin'],
  noExtras: ['不上传 · 不保存历史', 'No uploads or history'],
  stopOcr: ['停止等待', 'Stop waiting'],
  waitStop: [
    '已取消显示结果，系统识别结束后可继续。',
    'Result discarded. Wait for Windows OCR to finish.',
  ],
  changeText: ['替换已编辑的文字？', 'Replace edited text?'],
  changeHint: ['下次识别将替换这段文字。需要保留时请先复制。', 'Copy edited text before replacing it.'],
  dropHint: ['松开以打开图片', 'Drop to open image'],
};
let pref = 'system';
try {
  pref = localStorage.getItem('snap.lang') || 'system';
} catch {}
let lang;
function t(key) {
  return labels[key]?.[lang === 'zh-CN' ? 0 : 1] || key;
}
function localize() {
  lang =
    pref === 'system' ? (navigator.language.toLowerCase().startsWith('zh') ? 'zh-CN' : 'en') : pref;
  document.documentElement.lang = lang;
  document.querySelectorAll('[data-t]').forEach((e) => (e.textContent = t(e.dataset.t)));
  document.querySelectorAll('[data-label]').forEach((e) => {
    let name = t(e.dataset.label);
    e.title = name + (e.dataset.key ? '  ' + e.dataset.key : '');
    e.setAttribute('aria-label', name);
  });
}
window.addEventListener('storage', (e) => {
  if (e.key === 'snap.lang') {
    pref = e.newValue || 'system';
    localize();
  }
});
