# PromptPal

[English](README.en.md) | **简体中文**

[![CI](https://github.com/doom-9/prompt-pal/actions/workflows/ci.yml/badge.svg)](https://github.com/doom-9/prompt-pal/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/doom-9/prompt-pal)](https://github.com/doom-9/prompt-pal/releases/latest)
[![Platform](https://img.shields.io/badge/macOS-14.0%2B-blue)](https://github.com/doom-9/prompt-pal)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

一个 macOS 菜单栏工具：快速取用 Prompt，随时向本地大模型提问，按住 `⌥` 说话输入文字。为 Claude Code 等 CLI 编程工具设计，浮窗打开时原应用保持在前台，关闭后可以在原输入框继续输入。

## 特性

- **快速选择**：按 `⌥ Space` 呼出悬浮窗，搜索并复制一条 Prompt，可以浮在全屏或分屏终端上方。置顶的在最前，其余按使用次数和最近使用时间排序。
- **速问**：按 `⌥ A` 向本地大模型提问，回复逐字显示，支持连续追问。窗口开着时按住 `⌥` 说话，松开自动发送。
- **语音输入**：在任何应用里按住 `⌥` 说话，松开后文字自动输入到光标处。输入前由速问的模型去掉语气词、理顺语句（可关闭，也可改为正式语气），还可以填写常用词，帮助模型听对人名和术语；也可以打开“参考当前窗口的文字”，让本机的模型按眼前窗口里的内容判断用词。录音状态从屏幕刘海向下展开，没有刘海的屏幕则显示在顶部中间。录音时自动暂停正在播放的音乐和视频。
- **管理窗口**：编辑、置顶、删除 Prompt，修改快捷键、模型和语音设置，改动即时保存。
- **液态玻璃**：macOS 26 及以上使用系统的 Liquid Glass，更早的系统使用普通毛玻璃。

速问和语音输入需要兼容 OpenAI 接口的本地服务，默认连接本机的 oMLX（`http://127.0.0.1:8000`）。

## 下载与安装

前往 [GitHub Releases](https://github.com/doom-9/prompt-pal/releases/latest) 下载最新版本（Universal Binary，同时支持 Apple Silicon 与 Intel Mac）：

- **DMG 安装包**（推荐）：下载 `PromptPal-*-macos-universal.dmg`，双击打开后将 `PromptPal.app` 拖入 `Applications`。
- **ZIP 压缩包**：下载 `PromptPal-*-macos-universal.zip` 解压后移入 `/Applications`。

> **首次打开提示「无法验证开发者」或「已损坏」？**  
> 由于开源版本使用本地 ad-hoc 签名、未经过 Apple 公证（Notarization），首次从浏览器下载打开时可能被 macOS Gatekeeper 拦截。可在终端执行以下命令移除隔离属性后打开：
>
> ```bash
> xattr -cr /Applications/PromptPal.app
> open /Applications/PromptPal.app
> ```

## 权限

快速选择和文字速问不需要任何权限。语音输入需要前三项，最后一项只在打开“参考当前窗口的文字”后才需要，可以在“设置 → 语音输入”里逐项授权：

| 权限 | 用途 |
| --- | --- |
| 输入监控 | 监听是否按住 `⌥` |
| 麦克风 | 录音 |
| 辅助功能（新版 macOS 里叫“系统与 App 保护覆盖”） | 把文字自动粘贴到当前应用。不授权时，文字会留在剪贴板，按 `⌘V` 粘贴 |
| 屏幕录制（可选，默认关闭） | 开始录音时识别一次当前窗口里的文字。截图不保存，文字只发给本机的模型，不读取密码管理器的窗口 |

授权后需要重新启动 PromptPal。发布版使用 ad-hoc 签名，每次升级后可能要重新授权。

## 快捷键

| 快捷键 | 作用域 | 说明 |
| --- | --- | --- |
| `⌥ Space`（可自定义） | 全局 | 呼出 / 隐藏快速选择 |
| `⌥ A`（可自定义） | 全局 | 呼出 / 隐藏速问 |
| 按住 `⌥` | 全局 | 说话，松开后输入文字；速问开着时则发送给模型 |
| `↑` / `↓`、`Enter` | 快速选择 | 移动选中项、复制 |
| `⌘1` – `⌘5` | 快速选择 | 直接复制前 5 条 |
| `⌘N` | 快速选择 / 管理窗口 | 新建 Prompt |
| `⌘,` | 全部窗口 | 在快速选择里打开管理窗口，在其他窗口里打开设置 |
| `⌘K` | 速问 | 开始新对话 |
| `Esc` | 快速选择 / 速问 | 关闭；速问关闭后清空对话 |

## 数据存储

数据都在 `~/Library/Application Support/PromptPal/`：

- `prompts.json`：Prompt。文件损坏时会改名为 `.bak` 保留，并在界面提示。首次启动预置 3 条示例。
- `config.json`：设置，仅当前用户可读。从 1.x 升级时自动导入原来的设置。

速问的对话不会保存。

## 开发

用 [NSH](https://nsh.dev) 编写：界面是 TSX（`src/`），逻辑是 Rust（`ext/promptpal-core`），与系统打交道的部分单独成一层（`ext/promptpal-native`），以便以后支持 Windows。1.0.0 的 Swift 源码见 [`v1.0.0`](https://github.com/doom-9/prompt-pal/tree/v1.0.0) 标签。

环境要求：[rustup](https://rustup.rs)。NSH 和 Rust 的版本都由仓库固定，首次运行会自动下载。

```bash
# 查看全部命令
make

# 下载 NSH 和 Rust
make setup

# 打包并打开开发版（仅 macOS）
make app

# 提交前检查
make check

# 打包正式版到 dist/（仅 macOS），默认只支持 Apple 芯片
make release

# 同时支持 Intel
make release ARCH=universal
```

开发版叫 PromptPalDev，数据在 `~/Library/Application Support/PromptPal Dev/`，首次启动时复制一份正式版的 Prompt，之后互不影响。两个版本的快捷键相同，不要同时运行。

自己打包的应用默认用 ad-hoc 签名，每次重新打包后都要重新授权。想保留授权，可以在“钥匙串访问 → 证书助理 → 创建证书…”里建一个名为 `PromptPal Signing` 的自签名“代码签名”证书，打包命令会自动使用它。

推送 `v*` 标签会自动打包并发布。

## License

[MIT](LICENSE)
