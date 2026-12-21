//! The few choices that outlive a launch. A missing or damaged file simply
//! starts the tutorial again, with the sound on.
use crate::strings::APP_ID;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub sound: bool,
    pub tutorial_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound: true,
            tutorial_done: false,
        }
    }
}

fn path() -> Option<PathBuf> {
    let var = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let folder = if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else if cfg!(windows) {
        var("APPDATA")?
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
    };
    Some(folder.join(APP_ID).join("settings.json"))
}

impl Settings {
    fn parse(text: &str) -> Self {
        let value: Value = serde_json::from_str(text).unwrap_or_default();
        let default = Self::default();
        let get = |key: &str, or| value[key].as_bool().unwrap_or(or);
        Self {
            sound: get("sound", default.sound),
            tutorial_done: get("tutorial_done", default.tutorial_done),
        }
    }

    fn text(self) -> String {
        format!(
            "{:#}\n",
            json!({ "sound": self.sound, "tutorial_done": self.tutorial_done })
        )
    }

    pub fn load() -> Self {
        path()
            .and_then(|p| fs::read_to_string(p).ok())
            .map_or_else(Self::default, |text| Self::parse(&text))
    }

    // Losing a preference must never interrupt play. Replace the file in one
    // step, so a crash cannot leave half of it behind.
    pub fn save(self) {
        let Some(path) = path() else { return };
        let write = || {
            fs::create_dir_all(path.parent().unwrap())?;
            let draft = path.with_extension("json.tmp");
            fs::write(&draft, self.text())?;
            fs::rename(draft, &path)
        };
        if let Err(e) = write() {
            eprintln!("Could not save {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_a_round_trip_and_bad_files_fall_back() {
        let s = Settings {
            sound: false,
            tutorial_done: true,
        };
        assert_eq!(Settings::parse(&s.text()), s);
        for text in ["", "{", "[]", r#"{"sound": 3}"#] {
            assert_eq!(Settings::parse(text), Settings::default());
        }
    }
}
