//! Reads yb's optional config file into `Settings`.

use std::io::ErrorKind;

use yb_core::settings::{Settings, parse};

use crate::env::Env;
use crate::paths;

/// Loads settings from yb's config file.
///
/// Returns defaults with no line when the file is missing, and defaults plus one
/// `config: <path>: <parser message>` log line when it is unreadable or malformed.
pub fn load(env: &Env) -> (Settings, Option<String>) {
    let path = paths::config_file(env);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return (Settings::default(), None),
        Err(err) => {
            return (Settings::default(), Some(format!("config: {}: {err}", path.display())));
        }
    };
    match parse(&text) {
        Ok(settings) => (settings, None),
        Err(message) => (
            Settings::default(),
            Some(format!("config: {}: {message}", path.display())),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;
    use yb_core::settings::{Borders, Browser, Settings};

    use super::load;
    use crate::env::Env;
    use crate::paths::config_file;

    fn env_for(home: &Path) -> Env {
        Env::default().with("HOME", home.to_str().unwrap())
    }

    fn write_config(env: &Env, text: &str) -> std::path::PathBuf {
        let path = config_file(env);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn missing_file_gives_defaults_and_no_log_line() {
        let dir = TempDir::new().unwrap();
        let env = env_for(dir.path());
        assert_eq!(load(&env), (Settings::default(), None));
    }

    #[test]
    fn malformed_file_gives_defaults_and_a_log_line_with_the_path() {
        let dir = TempDir::new().unwrap();
        let env = env_for(dir.path());
        let path = write_config(&env, "[borders");
        let (settings, line) = load(&env);
        assert_eq!(settings, Settings::default());
        let line = line.unwrap();
        assert!(
            line.starts_with(&format!("config: {}: ", path.display())),
            "unexpected log line: {line:?}"
        );
        assert!(!line.contains('\n'), "expected one log line, got: {line:?}");
    }

    #[test]
    fn unknown_keys_and_tables_read_as_defaults_with_no_line() {
        let dir = TempDir::new().unwrap();
        let env = env_for(dir.path());
        write_config(&env, "theme = \"dark\"\n\n[future]\nenabled = true\n");
        assert_eq!(load(&env), (Settings::default(), None));
    }

    #[test]
    fn parses_both_keys_from_the_file() {
        let dir = TempDir::new().unwrap();
        let env = env_for(dir.path());
        write_config(
            &env,
            "[borders]\nbin = \"/opt/borders\"\n\n[browser]\nid = \"com.example.browser\"\n",
        );
        assert_eq!(
            load(&env),
            (
                Settings {
                    borders: Borders {
                        bin: Some("/opt/borders".to_owned())
                    },
                    browser: Browser {
                        id: Some("com.example.browser".to_owned())
                    },
                },
                None,
            )
        );
    }
}
