//! The prompt list and its file.

use std::cmp::Reverse;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{TimeDelta, Utc};
use uuid::Uuid;

use crate::file::{Access, back_up, write_atomic};
use crate::prompt::Prompt;

/// How long to wait after an edit before [`PromptStore::save_after_edit`].
pub const SAVE_DELAY: Duration = Duration::from_millis(250);

/// An edit not saved yet. Any later change makes it stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "the edit is only saved by `save_after_edit` or `flush`"]
pub struct PendingSave(u64);

/// The prompts, sorted for display, kept in step with `prompts.json`.
#[derive(Debug)]
pub struct PromptStore {
    path: PathBuf,
    prompts: Vec<Prompt>,
    last_error: Option<String>,
    revision: u64,
    unsaved: bool,
    /// The file could be neither read nor moved aside: writing would lose it.
    read_only: bool,
}

impl PromptStore {
    /// Reads `path`. A missing file starts with examples when `seed` is set;
    /// an unreadable one is moved aside and reported by [`Self::last_error`].
    pub fn open(path: impl Into<PathBuf>, seed: bool) -> Self {
        let mut store = Self {
            path: path.into(),
            prompts: Vec::new(),
            last_error: None,
            revision: 0,
            unsaved: false,
            read_only: false,
        };
        store.load(seed);
        store
    }

    pub fn prompts(&self) -> &[Prompt] {
        &self.prompts
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// The prompts whose title or content holds `query`, whatever its case.
    pub fn search(&self, query: &str) -> Vec<&Prompt> {
        let query = query.trim().to_lowercase();
        let holds = |text: &str| text.to_lowercase().contains(&query);
        self.prompts
            .iter()
            .filter(|prompt| query.is_empty() || holds(&prompt.title) || holds(&prompt.content))
            .collect()
    }

    pub fn add(&mut self, title: &str, content: &str, is_pinned: bool) -> Uuid {
        let prompt = Prompt::new(title, content, is_pinned, Utc::now());
        let id = prompt.id;
        self.prompts.push(prompt);
        self.sort_and_save();
        id
    }

    /// Changes a prompt's text. It keeps its place in the list, so that the
    /// list holds still while the user types, and the save is left to
    /// [`Self::save_after_edit`]. `None`: there is no such prompt.
    pub fn edit(&mut self, id: Uuid, title: &str, content: &str) -> Option<PendingSave> {
        let prompt = self.find(id)?;
        title.clone_into(&mut prompt.title);
        content.clone_into(&mut prompt.content);
        prompt.updated_at = Utc::now();
        self.revision += 1;
        self.unsaved = true;
        Some(PendingSave(self.revision))
    }

    /// Saves an edit once [`SAVE_DELAY`] has passed, unless a later change
    /// took its place.
    pub fn save_after_edit(&mut self, pending: PendingSave) {
        if pending.0 == self.revision {
            self.flush();
        }
    }

    /// Saves now what still waits, as when the app quits.
    pub fn flush(&mut self) {
        if self.unsaved {
            self.save();
        }
    }

    pub fn delete(&mut self, id: Uuid) {
        self.prompts.retain(|prompt| prompt.id != id);
        self.sort_and_save();
    }

    pub fn toggle_pin(&mut self, id: Uuid) {
        if let Some(prompt) = self.find(id) {
            prompt.is_pinned = !prompt.is_pinned;
            prompt.updated_at = Utc::now();
            self.sort_and_save();
        }
    }

    pub fn record_use(&mut self, id: Uuid) {
        if let Some(prompt) = self.find(id) {
            prompt.use_count += 1;
            prompt.last_used_at = Some(Utc::now());
            self.sort_and_save();
        }
    }

    fn find(&mut self, id: Uuid) -> Option<&mut Prompt> {
        self.prompts.iter_mut().find(|prompt| prompt.id == id)
    }

    fn load(&mut self, seed: bool) {
        let read = match fs::read(&self.path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                if seed {
                    self.prompts = examples();
                    self.sort_and_save();
                }
                return;
            }
            read => read.map_err(|error| error.to_string()),
        };
        let parsed = read
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|error| error.to_string()));
        match parsed {
            Ok(prompts) => {
                self.prompts = prompts;
                self.sort();
            }
            Err(error) => {
                self.last_error = Some(format!("无法读取 prompts.json：{error}"));
                self.read_only = back_up(&self.path).is_err();
            }
        }
    }

    fn sort_and_save(&mut self) {
        self.sort();
        self.revision += 1;
        self.save();
    }

    /// Pinned first, then the most used, then the latest.
    fn sort(&mut self) {
        self.prompts.sort_by_key(|prompt| {
            let latest = prompt.last_used_at.unwrap_or(prompt.updated_at);
            Reverse((
                prompt.is_pinned,
                prompt.use_count,
                latest,
                prompt.created_at,
            ))
        });
    }

    fn save(&mut self) {
        self.unsaved = false;
        let saved = if self.read_only {
            Err("原文件无法读取，也无法备份，为避免覆盖已停止保存".to_owned())
        } else {
            serde_json::to_vec_pretty(&self.prompts)
                .map_err(std::io::Error::from)
                .and_then(|json| write_atomic(&self.path, &json, Access::Default))
                .map_err(|error| error.to_string())
        };
        if let Err(error) = saved {
            self.last_error = Some(format!("保存失败：{error}"));
        }
    }
}

fn examples() -> Vec<Prompt> {
    let now = Utc::now();
    [
        (
            "Plan Mode - 先出方案再写代码",
            "先不要修改任何文件。请先阅读相关代码，列出你的实现方案、涉及的文件和潜在风险，等我确认后再动手。",
            true,
        ),
        (
            "Code Review - 检查边界条件与并发",
            "请仔细审查当前改动（git diff），重点检查空值处理、边界条件、错误路径以及潜在的并发问题，只汇报真正需要修复的问题。",
            true,
        ),
        (
            "Debug Root Cause - 定位根因",
            "不要猜测原因，也不要只修表面现象。请先收集报错上下文和相关调用链，给出最小复现与根因分析，再提出修复方案。",
            false,
        ),
    ]
    .into_iter()
    .zip(0..)
    .map(|((title, content, pinned), age)| {
        Prompt::new(title, content, pinned, now - TimeDelta::seconds(age))
    })
    .collect()
}
