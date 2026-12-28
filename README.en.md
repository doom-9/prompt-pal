# PromptPal

**English** | [简体中文](README.md)

[![CI](https://github.com/doom-9/prompt-pal/actions/workflows/ci.yml/badge.svg)](https://github.com/doom-9/prompt-pal/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/doom-9/prompt-pal)](https://github.com/doom-9/prompt-pal/releases/latest)
[![Platform](https://img.shields.io/badge/macOS-14.0%2B-blue)](https://github.com/doom-9/prompt-pal)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

A macOS menu bar tool: pick prompts quickly, ask a local model from anywhere, and hold `⌥` to dictate. It is made for CLI coding tools such as Claude Code: your app stays in front while a panel is open, and you can go on typing in the same field once it closes.

## Features

- **Picker**: `⌥ Space` opens a floating panel, over full-screen and tiled terminals too. Search and copy a prompt. Pinned prompts come first, the rest by how often and how recently you used them.
- **Quick Ask**: `⌥ A` asks a local model. Replies stream in, and you can ask follow-ups. While the panel is open, hold `⌥` to speak and let go to send.
- **Voice input**: hold `⌥` in any app, speak, and let go: the text is typed at the cursor. Quick Ask's model first drops filler words and tidies the sentences (you can turn this off, or make the text formal), and a list of your own words helps with names and terms. If you turn it on, models on this Mac also get the text of the current window as a hint. The recording status grows down from the notch, or shows at the top of screens without one. Music and videos pause while you speak.
- **Management window**: edit, pin and delete prompts, and change shortcuts, models and voice input. Changes are saved as you make them.
- **Liquid Glass** on macOS 26 and later, the system's blur before that.

Quick Ask and voice input need a local server with OpenAI's API. By default they connect to oMLX on this Mac (`http://127.0.0.1:8000`).

## Download & Install

Download the latest Universal Binary (Apple Silicon & Intel) from [GitHub Releases](https://github.com/doom-9/prompt-pal/releases/latest):

- **DMG Installer** (Recommended): Download `PromptPal-*-macos-universal.dmg`, open it, and drag `PromptPal.app` into `Applications`.
- **ZIP Archive**: Download `PromptPal-*-macos-universal.zip`, unzip it, and move `PromptPal.app` to `/Applications`.

> **Gatekeeper Notice on First Launch**  
> Open-source builds are ad-hoc signed without Apple Notarization. If macOS blocks the app on first launch, remove the quarantine attribute in Terminal:
>
> ```bash
> xattr -cr /Applications/PromptPal.app
> open /Applications/PromptPal.app
> ```

## Permissions

The picker and typed questions need no permissions. Voice input needs the first three, and the last one only if you let it read the current window. You can grant them one by one under Settings → 语音输入 (Voice Input):

| Permission | Used to |
| --- | --- |
| Input Monitoring | Notice that `⌥` is held |
| Microphone | Record |
| Accessibility ("System & App Protection Override" on recent macOS) | Paste the text into the current app. Without it the text stays on the clipboard: press `⌘V` |
| Screen Recording (optional, off by default) | Read the text of the current window once as recording starts. The picture is not saved, the text only goes to models on this Mac, and password managers are never read |

Restart PromptPal after granting them. Releases are signed ad hoc, so you may have to grant them again after an update.

## Keyboard Shortcuts

| Shortcut | Scope | Action |
| --- | --- | --- |
| `⌥ Space` (customizable) | Global | Open / close the picker |
| `⌥ A` (customizable) | Global | Open / close Quick Ask |
| Hold `⌥` | Global | Speak; the text is typed, or sent to the model while Quick Ask is open |
| `↑` / `↓`, `Enter` | Picker | Move the selection, copy |
| `⌘1` – `⌘5` | Picker | Copy one of the first five prompts |
| `⌘N` | Picker / Management | New prompt |
| `⌘,` | All windows | Open the management window from the picker, the settings from the others |
| `⌘K` | Quick Ask | New conversation |
| `Esc` | Picker / Quick Ask | Close; Quick Ask forgets the conversation |

## Data Storage

Everything is in `~/Library/Application Support/PromptPal/`:

- `prompts.json`: the prompts. A damaged file is kept as `.bak` and reported in the app. The first launch adds three examples.
- `config.json`: the settings, readable only by you. Settings of 1.x are imported when you upgrade.

Quick Ask's conversations are not saved.

## Development

PromptPal is written with [NSH](https://nsh.dev): the UI in TSX (`src/`), the logic in Rust (`ext/promptpal-core`), and what touches the system in a layer of its own (`ext/promptpal-native`), so that Windows can follow. The Swift source of 1.0.0 is at the [`v1.0.0`](https://github.com/doom-9/prompt-pal/tree/v1.0.0) tag.

Requirements: [rustup](https://rustup.rs). The repository pins the NSH and Rust versions, and the first run downloads them.

```bash
# List all commands
make

# Download NSH and Rust
make setup

# Package and open the development build (macOS only)
make app

# Check before committing
make check

# Package a release into dist/ (macOS only), for Apple silicon
make release

# For Intel Macs as well
make release ARCH=universal
```

The development build is called PromptPalDev and keeps its data in `~/Library/Application Support/PromptPal Dev/`. It starts with a copy of the released app's prompts; after that neither affects the other. Both use the same shortcuts, so do not run them together.

Apps you package yourself are signed ad hoc, so macOS asks for the permissions again after each build. To keep them, create a self-signed "Code Signing" certificate named `PromptPal Signing` in Keychain Access → Certificate Assistant → Create a Certificate…; the packaging commands use it when it is there.

Pushing a `v*` tag packages and publishes a release.

## License

[MIT](LICENSE)
