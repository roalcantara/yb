//! Optional user settings parsed from yb's config file.

use serde::Deserialize;

/// Settings read from `config.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Border settings (`[borders]`).
    pub borders: Borders,
    /// Browser settings (`[browser]`).
    pub browser: Browser,
}

/// `[borders]` settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Borders {
    /// The `borders` executable path.
    pub bin: Option<String>,
}

/// `[browser]` settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Browser {
    /// The default browser bundle identifier.
    pub id: Option<String>,
}

/// Parses a config file; unknown keys and tables are ignored.
///
/// # Errors
///
/// Returns the parser message when `text` is not valid TOML or a setting has the wrong type.
pub fn parse(text: &str) -> Result<Settings, String> {
    toml::from_str(text).map_err(|err| err.message().to_owned())
}

/// Returns the first non-empty of the environment value and the file value.
#[must_use]
pub fn pick<'a>(env: Option<&'a str>, file: Option<&'a str>) -> Option<&'a str> {
    env.filter(|value| !value.is_empty())
        .or_else(|| file.filter(|value| !value.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::{Borders, Browser, Settings, parse, pick};

    #[test]
    fn parses_both_keys() {
        let settings = parse(
            r#"
[borders]
bin = "/opt/borders"

[browser]
id = "com.example.browser"
"#,
        )
        .unwrap();
        assert_eq!(
            settings,
            Settings {
                borders: Borders {
                    bin: Some("/opt/borders".to_owned())
                },
                browser: Browser {
                    id: Some("com.example.browser".to_owned())
                },
            }
        );
    }

    #[test]
    fn unknown_keys_and_tables_read_as_defaults() {
        let settings = parse(
            r#"
theme = "dark"

[future]
enabled = true
"#,
        )
        .unwrap();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn malformed_toml_is_an_error() {
        assert!(parse("[borders").is_err());
    }

    #[test]
    fn pick_prefers_the_first_non_empty_value() {
        assert_eq!(pick(Some(""), Some("/f")), Some("/f"));
        assert_eq!(pick(Some("/e"), Some("/f")), Some("/e"));
        assert_eq!(pick(None, None), None);
    }
}
