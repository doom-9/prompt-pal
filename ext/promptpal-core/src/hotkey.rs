//! Global shortcuts, written as NSH writes them (`alt+space`).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A key with its modifiers. As text: `cmd+shift+p`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Command on a Mac, the Windows key elsewhere.
    pub cmd: bool,
    /// An NSH key name: `space`, `f5`, or what the key types without Shift.
    key: String,
}

/// The text is no shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidHotkey(String);

impl fmt::Display for InvalidHotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "无效的快捷键：{}", self.0)
    }
}

impl std::error::Error for InvalidHotkey {}

/// Keys NSH names by a word, and how to show them.
const NAMED_KEYS: [(&str, &str); 15] = [
    ("space", "Space"),
    ("enter", "Return"),
    ("tab", "Tab"),
    ("backspace", "Delete"),
    ("delete", "Forward Delete"),
    ("escape", "Esc"),
    ("insert", "Insert"),
    ("up", "↑"),
    ("down", "↓"),
    ("left", "←"),
    ("right", "→"),
    ("home", "Home"),
    ("end", "End"),
    ("pageup", "Page Up"),
    ("pagedown", "Page Down"),
];

/// The Mac's virtual key codes, which the Swift app stored.
#[rustfmt::skip]
const MAC_KEY_CODES: [(u32, &str); 81] = [
    (0, "a"), (1, "s"), (2, "d"), (3, "f"), (4, "h"), (5, "g"), (6, "z"), (7, "x"), (8, "c"),
    (9, "v"), (11, "b"), (12, "q"), (13, "w"), (14, "e"), (15, "r"), (16, "y"), (17, "t"),
    (18, "1"), (19, "2"), (20, "3"), (21, "4"), (22, "6"), (23, "5"), (24, "="), (25, "9"),
    (26, "7"), (27, "-"), (28, "8"), (29, "0"), (30, "]"), (31, "o"), (32, "u"), (33, "["),
    (34, "i"), (35, "p"), (36, "enter"), (37, "l"), (38, "j"), (39, "'"), (40, "k"), (41, ";"),
    (42, "\\"), (43, ","), (44, "/"), (45, "n"), (46, "m"), (47, "."), (48, "tab"),
    (49, "space"), (50, "`"), (51, "backspace"), (53, "escape"), (64, "f17"), (79, "f18"),
    (80, "f19"), (90, "f20"), (96, "f5"), (97, "f6"), (98, "f7"), (99, "f3"), (100, "f8"),
    (101, "f9"), (103, "f11"), (105, "f13"), (106, "f16"), (107, "f14"), (109, "f10"),
    (111, "f12"), (113, "f15"), (115, "home"), (116, "pageup"), (117, "delete"), (118, "f4"),
    (119, "end"), (120, "f2"), (121, "pagedown"), (122, "f1"), (123, "left"), (124, "right"),
    (125, "down"), (126, "up"),
];

impl Hotkey {
    /// Option and `key`: the default shortcuts.
    pub(crate) fn alt(key: &str) -> Self {
        Self {
            ctrl: false,
            alt: true,
            shift: false,
            cmd: false,
            key: key.to_owned(),
        }
    }

    /// The shortcut the Swift app stored: a virtual key code and Carbon's
    /// modifier bits. `None`: NSH has no name for the key.
    pub fn from_carbon(key_code: u32, modifiers: u32) -> Option<Self> {
        let (_, key) = MAC_KEY_CODES.iter().find(|(code, _)| *code == key_code)?;
        Some(Self {
            ctrl: modifiers & 0x1000 != 0,
            alt: modifiers & 0x0800 != 0,
            shift: modifiers & 0x0200 != 0,
            cmd: modifiers & 0x0100 != 0,
            key: (*key).to_owned(),
        })
    }

    /// As macOS shows shortcuts: `⇧⌘ P`.
    pub fn display_mac(&self) -> String {
        let mut text: String = [
            (self.ctrl, '⌃'),
            (self.alt, '⌥'),
            (self.shift, '⇧'),
            (self.cmd, '⌘'),
        ]
        .into_iter()
        .filter_map(|(held, symbol)| held.then_some(symbol))
        .collect();
        if !text.is_empty() {
            text.push(' ');
        }
        match NAMED_KEYS.iter().find(|(name, _)| *name == self.key) {
            Some((_, label)) => text.push_str(label),
            None => text.push_str(&self.key.to_uppercase()),
        }
        text
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.ctrl, "ctrl"),
            (self.alt, "alt"),
            (self.shift, "shift"),
            (self.cmd, "cmd"),
        ] {
            if held {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(&self.key)
    }
}

impl FromStr for Hotkey {
    type Err = InvalidHotkey;

    fn from_str(text: &str) -> Result<Self, InvalidHotkey> {
        let invalid = || InvalidHotkey(text.to_owned());
        let lower = text.to_ascii_lowercase();
        let (modifiers, key) = match lower.rsplit_once('+') {
            Some((modifiers, key)) => (Some(modifiers), key),
            None => (None, lower.as_str()),
        };
        let mut hotkey = Self {
            ctrl: false,
            alt: false,
            shift: false,
            cmd: false,
            key: key_name(key).ok_or_else(invalid)?.to_owned(),
        };
        for name in modifiers.into_iter().flat_map(|names| names.split('+')) {
            let held = match name {
                "ctrl" | "control" => &mut hotkey.ctrl,
                "alt" | "option" | "opt" => &mut hotkey.alt,
                "shift" => &mut hotkey.shift,
                "cmd" | "command" | "meta" | "super" | "win" => &mut hotkey.cmd,
                _ => return Err(invalid()),
            };
            *held = true;
        }
        Ok(hotkey)
    }
}

/// The one name used for a key NSH accepts under several.
fn key_name(key: &str) -> Option<&str> {
    let name = match key {
        "return" => "enter",
        "esc" => "escape",
        "del" => "delete",
        "arrowup" => "up",
        "arrowdown" => "down",
        "arrowleft" => "left",
        "arrowright" => "right",
        "plus" => "=",
        "minus" => "-",
        key => key,
    };
    let is_character = matches!(name.as_bytes(), [byte] if byte.is_ascii_graphic());
    let is_function = name
        .strip_prefix('f')
        .and_then(|number| number.parse().ok())
        .is_some_and(|number: u8| (1..=24).contains(&number));
    let is_named = NAMED_KEYS.iter().any(|(named, _)| *named == name);
    (is_character || is_function || is_named).then_some(name)
}

impl TryFrom<String> for Hotkey {
    type Error = InvalidHotkey;

    fn try_from(text: String) -> Result<Self, InvalidHotkey> {
        text.parse()
    }
}

impl From<Hotkey> for String {
    fn from(hotkey: Hotkey) -> Self {
        hotkey.to_string()
    }
}
