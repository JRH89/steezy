use crate::kitty_gfx::DecodedImage;
use crate::pane::PaneId;
use crate::terminal::AppEvent;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use winit::event_loop::EventLoopProxy;

pub const VIDEO_IMAGE_ID: u32 = 999_999;

pub struct VideoPlayer {
    stop_flag: Arc<AtomicBool>,
    child: Option<Child>,
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl VideoPlayer {
    /// Stream a video file via `ffmpeg` as 640x360 RGBA frames into `AppEvent::VideoFrame`.
    pub fn spawn(pane_id: PaneId, raw_path: &str, proxy: EventLoopProxy<AppEvent>) -> Option<Self> {
        let expanded = if let Some(rest) = raw_path.strip_prefix("~/") {
            dirs::home_dir()
                .map(|h| h.join(rest).to_string_lossy().to_string())
                .unwrap_or_else(|| raw_path.to_string())
        } else {
            raw_path.to_string()
        };

        let width: u32 = 640;
        let height: u32 = 360;
        let mut child = Command::new("ffmpeg")
            .args([
                "-re",
                "-i",
                &expanded,
                "-vf",
                "scale=640:360:force_original_aspect_ratio=decrease,pad=640:360:(ow-iw)/2:(oh-ih)/2",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;

        let mut stdout = child.stdout.take()?;
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_bg = stop_flag.clone();

        std::thread::Builder::new()
            .name(format!("steezy-video-{}", pane_id.0))
            .spawn(move || {
                let frame_bytes = (width * height * 4) as usize;
                let mut buf = vec![0u8; frame_bytes];
                while !stop_bg.load(Ordering::Relaxed) {
                    if stdout.read_exact(&mut buf).is_err() {
                        break;
                    }
                    let img = DecodedImage {
                        id: VIDEO_IMAGE_ID,
                        width,
                        height,
                        rgba: buf.clone(),
                    };
                    if proxy
                        .send_event(AppEvent::VideoFrame(pane_id, img))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .ok()?;

        Some(Self {
            stop_flag,
            child: Some(child),
        })
    }
}

/// Parse `OSC 999;<cmd>` payloads (`play=<path>`, `stop`, `browse=<url>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Osc999Action {
    PlayVideo(String),
    StopVideo,
    Browse(String),
}

pub fn parse_osc999_payload(buf: &[u8]) -> Option<Osc999Action> {
    let s = std::str::from_utf8(buf).ok()?;
    let rest = s.strip_prefix("999;")?;
    if let Some(p) = rest.strip_prefix("play=") {
        return Some(Osc999Action::PlayVideo(p.trim().to_string()));
    }
    if rest.trim() == "stop" {
        return Some(Osc999Action::StopVideo);
    }
    if let Some(u) = rest.strip_prefix("browse=") {
        return Some(Osc999Action::Browse(u.trim().to_string()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_osc999_media_and_browser_commands() {
        assert_eq!(
            parse_osc999_payload(b"999;play=~/Downloads/demo.mp4"),
            Some(Osc999Action::PlayVideo("~/Downloads/demo.mp4".into()))
        );
        assert_eq!(
            parse_osc999_payload(b"999;stop"),
            Some(Osc999Action::StopVideo)
        );
        assert_eq!(
            parse_osc999_payload(b"999;browse=https://news.ycombinator.com"),
            Some(Osc999Action::Browse("https://news.ycombinator.com".into()))
        );
    }
}
