//! hush: a small native desktop client for the Signal network, as a linked device.
//!
//! All protocol work (encryption, sessions, provisioning) is done by libsignal through
//! presage and libsignal-service-rs. This crate contains no cryptography of its own.

pub mod backend;
pub mod media;
pub mod model;
pub mod platform;
pub mod secrets;
#[cfg(feature = "snapshot")]
pub mod snapshot;
pub mod ui;

use std::path::PathBuf;

/// Where the database and log live. `HUSH_DATA_DIR` overrides the platform default
/// (`%LOCALAPPDATA%\hush\hush\data` on Windows, `~/Library/Application Support/dev.hush.hush`
/// on macOS, `~/.local/share/hush` on Linux).
pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("HUSH_DATA_DIR") {
        return Some(PathBuf::from(dir));
    }
    directories::ProjectDirs::from("dev", "hush", "hush").map(|d| d.data_local_dir().to_path_buf())
}

pub const DATABASE_FILE: &str = "hush.db";
