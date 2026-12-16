//! s7s: a k9s-style TUI (plus a `s7s session` CLI) for searching and resuming
//! Claude Code, Codex, and Antigravity sessions across multiple profiles.
//!
//! This library crate holds every application module so they are testable
//! without starting the binary. The `s7s` binary (`main.rs`) is a thin shim that
//! calls [`run`]; the CLI, TUI event loop, and terminal lifecycle live in
//! `runtime`.

mod agent_status;
mod bookmarks;
pub mod cache;
mod codex_app_server;
pub mod config;
pub mod demo;
pub mod filter;
pub mod full_search;
pub mod handoff;
pub mod model;
pub mod models;
pub mod normalize;
pub mod parser;
pub mod probe;
pub mod profile;
pub mod rename;
pub mod resume;
pub mod scan;
pub mod scratch;
pub mod session_cli;
pub mod session_context;
pub mod session_delete;
mod session_folder;
pub mod session_handoff;
mod session_workspace;
mod store_lock;
pub mod theme;
pub mod title;
pub mod ui;
pub mod usage;
pub mod usage_cli;
mod workspaces;

mod runtime;

pub use runtime::run;
