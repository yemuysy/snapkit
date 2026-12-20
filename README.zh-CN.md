# SnapKit 截图与贴图

[English](README.md) · [Windows x64 下载](https://github.com/yemuysy/snapkit/releases/latest) · [MIT](LICENSE)

用 **Ctrl+1** 框选画面，松手后按 **Ctrl+2**，截图会浮在其他应用上方。无需复制或先写文件。拖动贴图可以移动，滚轮或加减键缩放，按 Esc 关闭。编辑器会最小化，下一张贴图会替换上一张。

![标出需要核对的行](docs/screenshots/zh-CN/editor.png)

## 使用

下载并校验压缩包后，解压整个 SnapKit 目录，运行 `SnapKit.exe`。保留随附文件。需要 Windows x64 和 WebView2。按 **Ctrl+,** 或点击右上角的设置图标，选择跟随系统、简体中文或 English。

| 默认键位 | 操作 |
|---|---|
| Ctrl+1 | 拖动选区，Esc 或右键取消 |
| Ctrl+2 | 贴出当前画面，包含编辑结果。没有图时先选区 |
| Ctrl+3 | 从其他应用调用时截当前窗口。在编辑器内选择要截的窗口 |
| Ctrl+4 | 截取整个虚拟桌面并立即贴图 |
| Ctrl+Shift+1 / 2 / 3 | 编辑器内选区、选窗口、全屏，截完进入编辑器 |
| Ctrl+O / Ctrl+V | 打开或粘贴图像。也可拖入 PNG、JPEG 或 WebP |
| Ctrl+Z / Ctrl+Y | 撤销、重做 |
| Ctrl+E / Ctrl+C | 本地提取文字、复制画面。文字框内仍按文本选择复制 |
| Ctrl+T / Ctrl+S / Ctrl+Shift+S | 暂存、快速保存、另存为 |

四个数字快捷键默认启用，SnapKit 运行时可在其他程序中直接使用。打开设置可分别关闭或重新录入组合键，遇到冲突请换一个组合。SnapKit 会记住选择，退出时释放快捷键。关闭编辑器会关闭贴图、清空暂存并退出。没有登录自启、后台剪贴板监听或网络上传。

![截图入口](docs/screenshots/zh-CN/overview.png)

## 存储和隐私

- 默认仅打开编辑器。**临时截图**保留本次运行的副本。点击工具栏的收纳盒图标可以查看、重新编辑或清空。最多 20 张且合计不超过 256 MiB，达到任一上限时从最早的副本开始移除。默认目录为 `%TEMP%\SnapKit`，临时文件由应用独占，退出时释放清理，不是备份。
- **保存**把当前画布输出为独立 PNG，默认存到 Windows 图片文件夹下的 `SnapKit`。自动生成文件名，重名不会覆盖。**另存为**只改变本次路径。两个目录都可在设置里分别指定或恢复默认，只影响之后的操作。自选目录断开时可另存。
- 「截图后」还可选择自动暂存或保存**未打码的原图**，仅影响新截图。处理敏感内容时保留默认选项，遮盖后再存。若目标目录受同步工具管理，文件也可能被同步。清空暂存不会删除已经保存的文件。
- 窗口截图读取屏幕上的可见像素，包括其他窗口的遮挡。受保护画面可能为空白。全屏含所有显示器，总像素上限 3600 万。窗口移动或失效时重新选择。

![快捷键和目录设置](docs/screenshots/zh-CN/settings.png)

## 标注和 OCR

用 X 裁剪、P 画笔、A 箭头、R 矩形、T 文字、B 实色遮盖。复制、贴图、另存和 OCR 使用合并后的画布。修改不会改变以前保存或暂存的原图。识别依赖已安装的 Windows 语言组件。选择系统、中文或英文，必要时先裁剪。校对人名、数字和标点后再复制。关闭识别面板会丢弃仍在计算的结果，系统调用会先结束。暂未包含滚动截图、录屏和 GIF。

![可编辑的识别结果，示意数据](docs/screenshots/zh-CN/ocr.png)

以上为合成示例，识别面板使用测试文字。实际 Windows 识别结果因内容而异。

## 构建和验证

使用稳定版 Rust、Windows 构建工具、WebView2 和 Node.js。仓库自带前端资源。

```sh
node tests/strings.cjs
node scripts/ocr.cjs
cargo fmt --all --check
cargo test --locked --release --lib --bin SnapKit
cargo build --locked --release --bin SnapKit
```

`node tests/browser.cjs` 需要 Playwright 与 Chromium。仅在隔离副本中运行，它会用模拟系统调用检查中英文、深浅色和宽窄窗口，重新生成示意图。原生测试只操作合成位图和临时目录。正式使用前请在自己的屏幕、缩放和快捷键环境下验证。升级前保存图片，退出程序，保留旧目录，解压后整目录替换。回退时用旧目录启动。

见 [许可与依赖](THIRD-PARTY.txt)。
