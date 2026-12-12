//! The system clipboard. On Wayland it goes through `wl-copy` / `wl-paste`:
//! `wl-copy` keeps serving the text after we return, where an `arboard`
//! handle loses it as soon as it is dropped. Elsewhere, `arboard`.

use std::io::Write;
use std::process::{Command, Stdio};

fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

pub fn set(text: &str) {
    if wayland() {
        if let Ok(mut child) = Command::new("wl-copy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            // wl-copy forks to serve the clipboard; reap the parent.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return;
        }
    }
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(text.to_string());
    }
}

pub fn get() -> Option<String> {
    if wayland() {
        if let Ok(out) = Command::new("wl-paste").args(["--no-newline", "--type", "text"]).output() {
            if out.status.success() {
                return Some(String::from_utf8_lossy(&out.stdout).into_owned());
            }
        }
    }
    arboard::Clipboard::new().ok()?.get_text().ok()
}
