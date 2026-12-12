use crate::library::{Category, Entry, Kind};
use std::fs;
use std::path::{Path, PathBuf};

fn steam_root() -> Option<PathBuf> {
    [
        r"C:\Program Files (x86)\Steam",
        r"C:\Program Files\Steam",
        r"D:\Steam",
        r"D:\SteamLibrary",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.join("steamapps").exists())
}

/// Parses a VDF/ACF line like:   "name"		"Half-Life"
fn kv(line: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = line.split('"').collect();
    if parts.len() >= 4 {
        Some((parts[1].to_string(), parts[3].to_string()))
    } else {
        None
    }
}

fn steam_cover(root: &Path, appid: u32) -> Option<String> {
    let cache = root.join("appcache").join("librarycache");

    let old = cache.join(format!("{appid}_library_600x900.jpg"));
    if old.exists() {
        return Some(old.to_string_lossy().into_owned());
    }

    let dir = cache.join(appid.to_string());
    let Ok(rd) = fs::read_dir(&dir) else {
        return None;
    };
    for sub in rd.filter_map(|r| r.ok()) {
        let p = sub.path();
        if !p.is_dir() {
            continue;
        }
        let candidate = p.join("library_600x900.jpg");
        if candidate.exists() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

pub fn scan_steam() -> Vec<Entry> {
    let Some(root) = steam_root() else {
        return vec![];
    };
    let mut libs = vec![root.clone()];

    if let Ok(t) = fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        for line in t.lines() {
            if let Some((k, v)) = kv(line) {
                if k == "path" {
                    let p = PathBuf::from(v.replace("\\\\", "\\"));
                    if !libs.contains(&p) {
                        libs.push(p);
                    }
                }
            }
        }
    }

    let mut out = vec![];
    for lib in libs {
        let Ok(rd) = fs::read_dir(lib.join("steamapps")) else {
            continue;
        };
        for f in rd.filter_map(|r| r.ok()) {
            let name = f.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = fs::read_to_string(f.path()) else {
                continue;
            };
            let (mut appid, mut title) = (None, None);
            for line in text.lines() {
                if let Some((k, v)) = kv(line) {
                    match k.as_str() {
                        "appid" => appid = v.parse::<u32>().ok(),
                        "name" => title = Some(v),
                        _ => {}
                    }
                }
            }
            if let (Some(appid), Some(title)) = (appid, title) {
                if appid == 228980
                    || title.starts_with("Steamworks")
                    || title.starts_with("Proton")
                    || title.starts_with("Steam Linux Runtime")
                {
                    continue;
                }
                out.push(Entry {
                    name: title,
                    kind: Kind::Steam { appid },
                    category: Category::Game,
                    cover: steam_cover(&root, appid),
                });
            }
        }
    }
    out
}

pub fn scan_epic() -> Vec<Entry> {
    let dir = r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests";
    let Ok(rd) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut out = vec![];
    for f in rd.filter_map(|r| r.ok()) {
        if f.path().extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = fs::read_to_string(f.path()) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let name = v["DisplayName"].as_str().unwrap_or("");
        let loc = v["InstallLocation"].as_str().unwrap_or("");
        let exe = v["LaunchExecutable"].as_str().unwrap_or("");
        if name.is_empty() || exe.is_empty() {
            continue;
        }
        let exe_path = Path::new(loc).join(exe);
        let cover = crate::icons::cache_icon(&exe_path);
        out.push(Entry {
            name: name.to_string(),
            kind: Kind::Exe {
                path: exe_path.to_string_lossy().into_owned(),
            },
            category: Category::Game,
            cover,
        });
    }
    out
}