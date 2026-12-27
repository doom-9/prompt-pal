# PromptPal

**English** | [简体中文](README.md)

[![CI](https://github.com/doom-9/prompt-pal/actions/workflows/ci.yml/badge.svg)](https://github.com/doom-9/prompt-pal/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/doom-9/prompt-pal)](https://github.com/doom-9/prompt-pal/releases/latest)
[![Platform](https://img.shields.io/badge/macOS-14.0%2B-blue)](https://github.com/doom-9/prompt-pal)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

A lightweight native macOS menu bar utility for storing and picking prompts. Built for CLI coding workflows like Claude Code, it lets you summon a floating picker with a global hotkey and copy a prompt to the clipboard using the keyboard. Your original app stays active while the picker is open, and you can keep typing in the same field after it closes.

## Features

- **Instant Global Hotkey**: Press `⌥ Space` (configurable) from any app—including full-screen or tiled terminals—to open a Spotlight-style floating panel.
- **High-Frequency First**: Pin your favorite prompts to the top; remaining prompts are automatically sorted by usage count and recency.
- **Keyboard-First Selection**: Fuzzy search by title or content, navigate with `↑` / `↓` + `Enter`, or press `⌘1`–`⌘5` to copy the top 5 prompts immediately. IME-safe (`hasMarkedText()` guarded) so CJK input composition never triggers accidental selection.
- **In-App Management**: Split-view editor for creating, editing (with debounced auto-save), pinning, and deleting multi-line prompts, plus a Launch at Login toggle (`SMAppService`).
- **Zero Extra Permissions**: Built with native Swift (`SwiftUI` + `AppKit` `NSPanel`) and Carbon `RegisterEventHotKey`. Copies to the clipboard only—no Accessibility permissions required.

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

## Keyboard Shortcuts

| Shortcut | Scope | Action |
| --- | --- | --- |
| `⌥ Space` (customizable) | Global | Toggle the floating prompt picker |
| `↑` / `↓` | Picker | Move selection up / down |
| `Enter` | Picker | Copy selected prompt and return focus to previous app |
| `⌘1` – `⌘5` | Picker | Copy the 1st–5th visible prompt and return focus |
| `⌘N` | Picker / Menu Bar | Open Management window with a new prompt |
| `⌘,` | Picker / Menu Bar | Open Management & Settings window |
| `Esc` | Picker | Dismiss without copying |

## Data Storage

- Prompts are stored locally at `~/Library/Application Support/PromptPal/prompts.json`.
- If `prompts.json` is ever corrupted, PromptPal automatically rotates it to a timestamped `.bak` file in the same directory and notifies you in the UI.
- First launch seeds 3 starter prompts so you can test the workflow right away.

## Development

PromptPal is being rewritten with [NSH](https://nsh.dev) (Rust + TSX) so that it can support Windows later. Until that is done this branch does not build the full app: download 1.0.0 from [Releases](https://github.com/doom-9/prompt-pal/releases/latest). Its Swift source is at the [`v1.0.0`](https://github.com/doom-9/prompt-pal/tree/v1.0.0) tag.

Requirements: [rustup](https://rustup.rs). The repository pins the NSH and Rust versions, and the first run downloads them.

```bash
# List all commands
make

# Download NSH and Rust
make setup

# Package and open the development build (macOS only; voice input so far)
make app
```

Releases are paused until the new version can be packaged.

## License

[MIT](LICENSE)
