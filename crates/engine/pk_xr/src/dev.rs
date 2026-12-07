//! `key=value` lines: the options a test run on a headset reads from a file
//! beside the app (nobody is wearing it to choose them).

use std::collections::BTreeMap;

/// The settings in `text`: one `key=value` a line, blanks round each side
/// trimmed; lines without `=` and lines starting with `#` are skipped.
pub fn parse(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// Settings read from a file, with typed lookups.
#[derive(Clone, Debug, Default)]
pub struct Settings(pub BTreeMap<String, String>);

impl Settings {
    pub fn parse(text: &str) -> Self {
        Self(parse(text))
    }

    /// The file's settings, or none if it can't be read.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path)
            .map(|t| Self::parse(&t))
            .unwrap_or_default()
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    /// Set to anything but `0`.
    pub fn on(&self, key: &str) -> bool {
        self.get(key).is_some_and(|v| v != "0")
    }

    /// A number, or `default` if it is missing or not one.
    pub fn num<T: std::str::FromStr>(&self, key: &str, default: T) -> T {
        self.get(key)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_become_settings() {
        let s = Settings::parse("view = ride\n# a note\nstats=1\nscale=0.8\nquiet=0\nnonsense\n");
        assert_eq!(s.get("view"), Some("ride"));
        assert!(s.on("stats") && !s.on("quiet") && !s.on("absent"));
        assert_eq!(s.num("scale", 1.0f32), 0.8);
        assert_eq!(s.num("view", 2u32), 2);
        assert_eq!(s.0.len(), 4);
    }
}
