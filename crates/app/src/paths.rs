//! Where the user's files are kept.
//!
//! | | Windows | Linux |
//! | --- | --- | --- |
//! | Preferences | `%LOCALAPPDATA%/miktexit` | `$XDG_CONFIG_HOME/miktexit`, else `~/.config/miktexit` |
//! | History | `%LOCALAPPDATA%/miktexit` | `$XDG_DATA_HOME/miktexit`, else `~/.local/share/miktexit` |

use std::path::PathBuf;

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The folder for preferences.
pub fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    base.map(|d| d.join("miktexit"))
}

/// Where a Linux desktop keeps a user's own data: menu entries, icons.
#[cfg(not(windows))]
pub fn data_home() -> Option<PathBuf> {
    var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("share")))
}

/// The folder for what the user made: the history.
pub fn data_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("share")))
    };
    base.map(|d| d.join("miktexit"))
}
