use crate::library::Kind;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
fn shell_start(target: &str) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", target])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[cfg(not(windows))]
fn shell_start(target: &str) {
    // macOS: `open` handles URLs and .app bundles.
    let _ = Command::new("open").arg(target).spawn();
}

pub fn launch(kind: &Kind) {
    match kind {
        Kind::Steam { appid } => shell_start(&format!("steam://rungameid/{appid}")),
        Kind::Exe { path } => {
            let p = Path::new(path);
            let mut cmd = Command::new(p);
            if let Some(dir) = p.parent() {
                cmd.current_dir(dir);
            }
            if cmd.spawn().is_err() {
                shell_start(path);
            }
        }
    }
}