//! Nimaigai — navigateur macOS en Rust sur Chromium (CEF).

pub mod app;
pub mod blocker;
pub mod handlers;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod privacy;
pub mod state;
pub mod tor;
pub mod ui;

pub use cef;
