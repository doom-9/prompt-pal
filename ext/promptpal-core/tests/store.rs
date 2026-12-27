//! Ports `PromptStoreTests.swift`, then the file format and what must not
//! lose data.

use std::fs;
use std::path::PathBuf;

use promptpal_core::prompt::Prompt;
use promptpal_core::store::PromptStore;
use tempfile::TempDir;

const SWIFT_FILE: &str = include_str!("fixtures/swift-prompts.json");

fn temp() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("PromptPal/prompts.json");
    (dir, path)
}

fn temp_with(content: &str) -> (TempDir, PathBuf) {
    let (dir, path) = temp();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    (dir, path)
}

fn titles<'a>(prompts: impl IntoIterator<Item = &'a Prompt>) -> Vec<&'a str> {
    prompts
        .into_iter()
        .map(|prompt| prompt.title.as_str())
        .collect()
}

#[test]
fn first_launch_seeds_examples() {
    let (_dir, path) = temp();
    let store = PromptStore::open(&path, true);
    assert_eq!(store.prompts().len(), 3);
    assert_eq!(store.last_error(), None);
    assert_eq!(
        titles(PromptStore::open(&path, false).prompts()),
        titles(store.prompts())
    );
}

#[test]
fn sorts_by_pin_then_use_count_then_recency() {
    let (_dir, path) = temp();
    let mut store = PromptStore::open(&path, false);
    store.add("Low Pinned", "a", true);
    let high = store.add("High Unpinned", "b", false);
    let low = store.add("Low Unpinned", "c", false);
    store.record_use(high);
    store.record_use(high);
    store.record_use(low);
    assert_eq!(
        titles(store.prompts()),
        ["Low Pinned", "High Unpinned", "Low Unpinned"]
    );
}

#[test]
fn search_matches_title_and_content_whatever_the_case() {
    let (_dir, path) = temp();
    let mut store = PromptStore::open(&path, false);
    store.add("Code Review", "Check nil values", false);
    store.add("Commit", "Generate git diff message", false);
    assert_eq!(store.search("   \n ").len(), 2);
    assert_eq!(titles(store.search("DIFF")), ["Commit"]);
    assert_eq!(titles(store.search(" review ")), ["Code Review"]);
    assert!(store.search("nonexistent-xyz").is_empty());
}

#[test]
fn record_use_counts_and_persists() {
    let (_dir, path) = temp();
    let mut store = PromptStore::open(&path, false);
    let id = store.add("Debug", "Collect logs first", false);
    store.record_use(id);
    let reopened = PromptStore::open(&path, false);
    assert_eq!(reopened.prompts()[0].id, id);
    assert_eq!(reopened.prompts()[0].use_count, 1);
    assert!(reopened.prompts()[0].last_used_at.is_some());
}

#[test]
fn a_damaged_file_is_backed_up() {
    let (_dir, path) = temp_with("{ invalid json");
    let store = PromptStore::open(&path, true);
    assert!(
        store
            .last_error()
            .unwrap()
            .starts_with("无法读取 prompts.json")
    );
    assert!(store.prompts().is_empty());
    let backup = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|extension| extension == "bak"))
        .unwrap();
    assert_eq!(fs::read_to_string(backup).unwrap(), "{ invalid json");
}

#[test]
fn an_edit_does_not_move_the_prompt() {
    let (_dir, path) = temp();
    let mut store = PromptStore::open(&path, false);
    let first = store.add("First", "1", false);
    store.add("Second", "2", false);
    let _pending = store.edit(first, "First Edited", "1").unwrap();
    assert_eq!(titles(store.prompts()), ["Second", "First Edited"]);
}

#[test]
fn only_the_last_edit_saves() {
    let (_dir, path) = temp();
    let mut store = PromptStore::open(&path, false);
    let id = store.add("A", "", false);
    let first = store.edit(id, "AB", "").unwrap();
    let second = store.edit(id, "ABC", "").unwrap();
    let on_disk = || titles(PromptStore::open(&path, false).prompts()).join(",");
    store.save_after_edit(first);
    assert_eq!(on_disk(), "A");
    store.save_after_edit(second);
    assert_eq!(on_disk(), "ABC");
    let _pending = store.edit(id, "ABCD", "").unwrap();
    store.flush();
    assert_eq!(on_disk(), "ABCD");
}

#[test]
fn deletes_and_pins() {
    let (_dir, path) = temp();
    let mut store = PromptStore::open(&path, false);
    let first = store.add("First", "", false);
    let second = store.add("Second", "", false);
    store.toggle_pin(first);
    assert_eq!(titles(store.prompts()), ["First", "Second"]);
    store.delete(second);
    assert_eq!(titles(PromptStore::open(&path, false).prompts()), ["First"]);
}

#[test]
fn reads_and_writes_the_swift_apps_format() {
    let (_dir, path) = temp_with(SWIFT_FILE);
    let mut store = PromptStore::open(&path, true);
    assert_eq!(store.last_error(), None);
    assert_eq!(
        store.prompts()[0].content,
        "请仔细审查当前改动（git diff）\n路径：src/main.rs"
    );
    assert_eq!(store.prompts()[1].display_title(), "未命名 Prompt");

    // Pinning twice writes the file again, changing only `updatedAt`.
    let id = store.prompts()[0].id;
    store.toggle_pin(id);
    store.toggle_pin(id);
    let parse = |text: &str| {
        let mut json: serde_json::Value = serde_json::from_str(text).unwrap();
        json[0]
            .as_object_mut()
            .unwrap()
            .remove("updatedAt")
            .unwrap();
        json
    };
    let written = fs::read_to_string(&path).unwrap();
    assert_eq!(parse(&written), parse(SWIFT_FILE));
    // Swift's `.iso8601` accepts no fractions of a second.
    let updated =
        serde_json::from_str::<serde_json::Value>(&written).unwrap()[0]["updatedAt"].clone();
    assert_eq!(
        updated.as_str().unwrap().len(),
        "2026-11-20T08:00:00Z".len()
    );
}

#[cfg(unix)]
#[test]
fn never_overwrites_a_file_it_could_not_back_up() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, path) = temp_with("{ invalid json");
    let folder = path.parent().unwrap();
    let set_mode = |mode| fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
    set_mode(0o500);
    if fs::write(folder.join("probe"), "").is_ok() {
        return; // Run as root, who may write anywhere.
    }
    let mut store = PromptStore::open(&path, true);
    set_mode(0o700);
    store.add("New", "", false);
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ invalid json");
    assert!(store.last_error().unwrap().starts_with("保存失败"));
}

#[test]
fn a_preview_is_one_short_line() {
    let (_dir, path) = temp();
    let mut store = PromptStore::open(&path, false);
    let mut preview = |content: &str| {
        let id = store.add("t", content, false);
        let prompt = store.prompts().iter().find(|prompt| prompt.id == id);
        prompt.unwrap().preview()
    };
    assert_eq!(preview("\n 第一行\n\n第二行 "), "第一行 第二行");
    assert_eq!(preview(" \n "), "（空内容）");
    assert_eq!(preview(&"长".repeat(1000)).chars().count(), 200);
}
