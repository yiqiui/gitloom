//! `gitloom-core` talks to the `git` executable so the application behaves exactly like the
//! user's command-line git (credentials, hooks, SSH and configuration all come for free).

pub mod ai_commit;
pub mod diff;
pub mod commit_menu;
pub mod error;
pub mod executor;
pub mod graph;
pub mod i18n;
pub mod local_history;
pub mod model;
pub mod parser;
pub mod scratch;
pub mod service;
pub mod settings;
pub mod web;

pub use error::{Error, Result};
