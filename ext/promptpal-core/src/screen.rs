//! What the window in front says, as a hint at how the words just spoken are
//! written. It only goes to models on this machine.

/// Password managers: their windows are never read.
const SECRET_APPS: [&str; 15] = [
    "com.1password.",
    "com.agilebits.",
    "com.apple.keychainaccess",
    "com.apple.Passwords",
    "com.bitwarden.",
    "com.callpod.keepermac",
    "com.dashlane.",
    "com.keepersecurity.",
    "com.lastpass.",
    "com.markmcguill.strongbox",
    "com.nordpass.",
    "com.sibersystems.RoboForm",
    "in.sinew.Enpass",
    "me.proton.pass",
    "org.keepassx",
];

/// Whether the app with this bundle id shows passwords.
pub fn holds_secrets(app: &str) -> bool {
    let app = app.to_lowercase();
    SECRET_APPS
        .iter()
        .any(|secret| app.starts_with(&secret.to_lowercase()))
}

/// The most telling of `lines`, which go from the top of the window to the
/// bottom, in at most `limit` characters: the last ones, as one mostly types
/// below what was written before, and the names from further up.
pub fn digest(lines: &[String], limit: usize) -> String {
    let mut room = limit * 2 / 3;
    let mut last: Vec<&str> = Vec::new();
    let mut above = lines.len();
    while let Some(line) = above.checked_sub(1).map(|at| lines[at].trim()) {
        let length = line.chars().count() + 1;
        if says_something(line) && !last.contains(&line) {
            if length > room {
                break;
            }
            room -= length;
            last.push(line);
        }
        above -= 1;
    }
    last.reverse();
    let last = last.join("\n");

    let mut room = limit - last.chars().count();
    let mut names: Vec<&str> = Vec::new();
    for name in lines[..above].iter().rev().flat_map(|line| names_in(line)) {
        let length = name.len() + 2;
        if length <= room && !names.contains(&name) && !last.contains(name) {
            room -= length;
            names.push(name);
        }
    }
    match (names.is_empty(), last.is_empty()) {
        (true, _) => last,
        (false, true) => names.join(", "),
        (false, false) => format!("{}\n{last}", names.join(", ")),
    }
}

/// Not just a number, a time or an icon taken for a letter.
fn says_something(line: &str) -> bool {
    line.chars().filter(|c| c.is_alphabetic()).count() >= 2
}

/// Words one can not guess the spelling of, such as `PromptPal`, `Qwen3` and
/// `config.json`. Those of other scripts can not be told from the rest.
fn names_in(line: &str) -> impl Iterator<Item = &str> {
    let is_joint = |c: char| matches!(c, '.' | '-' | '_');
    line.split(move |c: char| !c.is_ascii_alphanumeric() && !is_joint(c))
        .map(move |word| word.trim_matches(is_joint))
        .filter(|word| {
            let is_hash = || word.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
            (3..=32).contains(&word.len())
                && word.starts_with(|c: char| c.is_ascii_alphabetic())
                && word.chars().skip(1).any(|c| !c.is_ascii_lowercase())
                && !is_hash()
        })
}
