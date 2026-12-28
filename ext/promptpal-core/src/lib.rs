//! PromptPal's logic, free of any platform, UI or network code: the caller
//! supplies time-outs, HTTP and system calls, so all of it runs in tests.

pub mod audio;
pub mod chat;
pub mod config;
pub mod conversation;
mod file;
pub mod hold;
pub mod hotkey;
pub mod media;
pub mod polish;
pub mod prompt;
pub mod screen;
pub mod service;
pub mod store;
pub mod transcription;
pub mod voice;
pub mod wav;
