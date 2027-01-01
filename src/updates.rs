//! Telling people once that `ztl` has been updated.
//!
//! The last version they were told about is kept in a small file of its own, because
//! many people share their config between computers.

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

/// This version of `ztl`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where to read about new versions.
pub const WHATS_NEW: &str = "https://tomlarcher.com/zonetimeline-tui/whats-new";

/// Where the last version seen is kept.
pub fn record_path() -> Option<PathBuf> {
    let dirs = ProjectDirs::from("", "", "zonetimeline-tui")?;
    let folder = dirs.state_dir().unwrap_or_else(|| dirs.data_local_dir());
    Some(folder.join("last-version"))
}

/// Whether `version` is the first with new features since the one recorded at `path`,
/// which it replaces. Without a record, `used_before` tells an update from a first run.
///
/// Says no if the record can't be written, rather than yes every time.
pub fn is_news(path: &Path, version: &str, used_before: bool) -> bool {
    let seen = fs::read_to_string(path)
        .ok()
        .and_then(|text| release(&text));
    if seen >= release(version) {
        return false;
    }
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(path, format!("{version}\n")));
    written.is_ok() && (seen.is_some() || used_before)
}

/// The part of a version that changes with new features: `0.13.2` -> `(0, 13)`.
fn release(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.trim().split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What happens on running each version in turn, from a record of `seen`.
    fn news(seen: Option<&str>, used_before: bool, versions: &[&str]) -> Vec<bool> {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new folder").join("last-version");
        if let Some(seen) = seen {
            fs::create_dir(path.parent().unwrap()).unwrap();
            fs::write(&path, seen).unwrap();
        }
        let run = |version: &&str| is_news(&path, version, used_before);
        versions.iter().map(run).collect()
    }

    #[test]
    fn an_update_is_news_once() {
        assert_eq!(
            news(Some("0.13.0\n"), true, &["0.14.0", "0.14.0"]),
            [true, false]
        );
        assert_eq!(
            news(Some("0.9.4"), true, &["0.10.0", "1.0.0"]),
            [true, true]
        );
    }

    #[test]
    fn a_first_run_is_not_news_but_the_next_update_is() {
        assert_eq!(news(None, false, &["0.13.0", "0.14.0"]), [false, true]);
    }

    #[test]
    fn coming_from_a_version_that_kept_no_record_is_news_once() {
        assert_eq!(news(None, true, &["0.13.0", "0.13.0"]), [true, false]);
        assert_eq!(
            news(Some("gibberish"), true, &["0.13.0", "0.13.0"]),
            [true, false]
        );
    }

    #[test]
    fn fixes_and_older_versions_are_not_news() {
        assert_eq!(
            news(Some("0.13.0"), true, &["0.13.1", "0.13.0"]),
            [false, false]
        );
        // Two installs side by side must not take turns announcing themselves.
        assert_eq!(
            news(Some("0.14.0"), true, &["0.13.0", "0.14.0", "0.13.0"]),
            [false; 3]
        );
    }

    #[test]
    fn nothing_is_said_where_it_could_not_be_remembered() {
        let folder = tempfile::tempdir().unwrap();
        // A file where the folder should be.
        let blocked = folder.path().join("file");
        fs::write(&blocked, "").unwrap();
        assert!(!is_news(&blocked.join("last-version"), "0.13.0", true));
    }
}
