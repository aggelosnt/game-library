use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub enum Kind {
    Steam { appid: u32 },
    Exe { path: String },
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub enum Category {
    Game,
    App,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    pub category: Category,
    pub cover: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Library {
    pub entries: Vec<Entry>,
    pub close_on_launch: bool,
    #[serde(default)]
    pub dark_mode: bool,
}

fn data_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("gamelib").join("library.json")
}

impl Library {
    pub fn load() -> Self {
        std::fs::read_to_string(data_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = data_path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
    }

    pub fn merge(&mut self, found: Vec<Entry>) -> usize {
        let mut added = 0;
        for e in found {
            if !self.entries.iter().any(|x| x.kind == e.kind) {
                self.entries.push(e);
                added += 1;
            }
        }
        self.entries
            .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        added
    }
}