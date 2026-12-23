//! One-time copy of yb's state from the old dots folder.
//!
//! Remove in a later release, with the old path.

use std::fs;
use std::path::PathBuf;

use crate::env::Env;
use crate::paths::state_dir;

const COPIED_FILES: [&str; 3] = ["yabai-bin", "border", "yabai-sudoers.sha256"];

/// Copies the old state files into yb's state folder once, when the new folder does not exist yet.
///
/// The old folder is `$HOME/.local/state/dots`. Copy only: the old files stay, and failures are ignored.
/// The files are copied into a staging folder that is renamed into place, so a concurrent yb never sees
/// the new folder half filled.
pub fn migrate_state(env: &Env) {
    let Some(home) = env.get_non_empty("HOME") else {
        return;
    };
    let from = PathBuf::from(home).join(".local/state/dots");
    let to = state_dir(env);
    if to.exists() || !from.is_dir() {
        return;
    }
    let Some(parent) = to.parent() else {
        return;
    };
    let staging = parent.join(format!(".yb-migrating-{}", std::process::id()));
    if fs::create_dir_all(parent).is_err() || fs::create_dir(&staging).is_err() {
        return;
    }
    for name in COPIED_FILES {
        let source = from.join(name);
        if source.is_file() {
            let _ = fs::copy(&source, staging.join(name));
        }
    }
    if fs::rename(&staging, &to).is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;

    use super::migrate_state;
    use crate::env::Env;

    const COPIED: [&str; 3] = ["yabai-bin", "border", "yabai-sudoers.sha256"];

    fn env_with_home(home: &Path) -> Env {
        Env::default().with("HOME", home.to_str().unwrap())
    }

    fn new_state_dir(home: &Path) -> PathBuf {
        home.join(".local/state/yb")
    }

    fn old_state_dir(home: &Path) -> PathBuf {
        home.join(".local/state/dots")
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn copies_the_three_files_byte_for_byte_and_leaves_the_old_folder_unchanged() {
        let dir = TempDir::new().unwrap();
        let home = dir.path();
        let old = old_state_dir(home);
        fs::create_dir_all(&old).unwrap();
        let contents: [(&str, &[u8]); 5] = [
            ("yabai-bin", b"/opt/y/yabai\n"),
            ("border", b"100 0xff00ff\n"),
            ("yabai-sudoers.sha256", b"abc123 /opt/y/yabai\n"),
            ("yb.log", b"old log line\n"),
            ("tiling.log", b"old trace line\n"),
        ];
        for (name, body) in contents {
            fs::write(old.join(name), body).unwrap();
        }

        migrate_state(&env_with_home(home));

        let new = new_state_dir(home);
        assert_eq!(names_in(&new), vec!["border", "yabai-bin", "yabai-sudoers.sha256"]);
        for name in COPIED {
            assert_eq!(fs::read(new.join(name)).unwrap(), fs::read(old.join(name)).unwrap());
        }
        for (name, body) in contents {
            assert_eq!(fs::read(old.join(name)).unwrap(), body);
        }
        assert_eq!(names_in(&home.join(".local/state")), vec!["dots", "yb"]);
    }

    #[test]
    fn does_not_copy_when_the_new_folder_exists_without_yabai_bin() {
        let dir = TempDir::new().unwrap();
        let home = dir.path();
        let old = old_state_dir(home);
        fs::create_dir_all(&old).unwrap();
        for name in COPIED {
            fs::write(old.join(name), format!("old {name}")).unwrap();
        }
        let new = new_state_dir(home);
        fs::create_dir_all(&new).unwrap();

        migrate_state(&env_with_home(home));

        assert!(names_in(&new).is_empty(), "unexpected files: {:?}", names_in(&new));
    }

    #[test]
    fn copies_only_border_when_it_is_the_only_file_present() {
        let dir = TempDir::new().unwrap();
        let home = dir.path();
        let old = old_state_dir(home);
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("border"), b"100 0xff00ff\n").unwrap();

        migrate_state(&env_with_home(home));

        let new = new_state_dir(home);
        assert_eq!(names_in(&new), vec!["border"]);
        assert_eq!(fs::read(new.join("border")).unwrap(), b"100 0xff00ff\n");
    }

    #[test]
    fn does_not_create_the_new_folder_without_the_old_folder() {
        let dir = TempDir::new().unwrap();
        let home = dir.path();

        migrate_state(&env_with_home(home));

        assert!(!new_state_dir(home).exists());
    }
}
