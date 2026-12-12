//! Crisp offscreen Chromium browser rendered onto steezy's GPU surface via CDP.

use crate::pane::PaneId;
use crate::terminal::AppEvent;
use base64::Engine;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use tungstenite::{connect, Message};
use winit::event_loop::EventLoopProxy;

#[derive(Clone)]
pub struct WebFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub seq: u64,
}

enum WebCmd {
    Navigate(String),
    Back,
    Reload,
    Resize(u32, u32),
    Mouse {
        kind: &'static str,
        x: f64,
        y: f64,
        button: &'static str,
        delta_y: f64,
        click_count: i32,
    },
    Key {
        kind: &'static str,
        text: String,
        key: String,
        code: String,
        vk: i32,
        modifiers: i32,
    },
    Quit,
}

pub struct WebView {
    frame: Arc<Mutex<Option<WebFrame>>>,
    url: Arc<Mutex<String>>,
    cmd_tx: Sender<WebCmd>,
    child: Arc<Mutex<Option<Child>>>,
    user_data_dir: PathBuf,
}

fn find_chromium() -> Option<&'static str> {
    for bin in ["chromium", "google-chrome-stable", "google-chrome", "chromium-browser"] {
        if Command::new("which")
            .arg(bin)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return Some(bin);
        }
    }
    None
}

impl WebView {
    pub fn spawn(
        initial_url: &str,
        width: u32,
        height: u32,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Option<Self> {
        let bin = find_chromium()?;
        let w = width.max(320);
        let h = height.max(240);
        let user_data_dir = std::env::temp_dir().join(format!(
            "steezy-web-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&user_data_dir);

        let mut child = Command::new(bin)
            .args([
                "--headless=new",
                "--remote-debugging-port=0",
                &format!("--user-data-dir={}", user_data_dir.display()),
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-gpu-sandbox",
                "--hide-scrollbars",
                &format!("--window-size={w},{h}"),
                initial_url,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .ok()?;

        let stderr = child.stderr.take()?;
        let child_arc = Arc::new(Mutex::new(Some(child)));
        let frame = Arc::new(Mutex::new(None));
        let url_state = Arc::new(Mutex::new(initial_url.to_string()));
        let (cmd_tx, cmd_rx) = mpsc::channel::<WebCmd>();

        let frame_c = frame.clone();
        let url_c = url_state.clone();
        std::thread::Builder::new()
            .name("steezy-webview".into())
            .spawn(move || {
                run_cdp_loop(stderr, w, h, frame_c, url_c, cmd_rx, proxy);
            })
            .ok()?;

        Some(Self {
            frame,
            url: url_state,
            cmd_tx,
            child: child_arc,
            user_data_dir,
        })
    }

    pub fn current_frame(&self) -> Option<WebFrame> {
        self.frame.lock().ok().and_then(|g| g.clone())
    }

    pub fn current_url(&self) -> String {
        self.url.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn navigate(&self, url: String) {
        if let Ok(mut g) = self.url.lock() {
            *g = url.clone();
        }
        let _ = self.cmd_tx.send(WebCmd::Navigate(url));
    }

    pub fn back(&self) {
        let _ = self.cmd_tx.send(WebCmd::Back);
    }

    pub fn reload(&self) {
        let _ = self.cmd_tx.send(WebCmd::Reload);
    }

    pub fn resize(&self, w: u32, h: u32) {
        let _ = self.cmd_tx.send(WebCmd::Resize(w.max(320), h.max(240)));
    }

    pub fn mouse_move(&self, x: f64, y: f64) {
        let _ = self.cmd_tx.send(WebCmd::Mouse {
            kind: "mouseMoved",
            x,
            y,
            button: "none",
            delta_y: 0.0,
            click_count: 0,
        });
    }

    pub fn mouse_press(&self, x: f64, y: f64, down: bool) {
        let _ = self.cmd_tx.send(WebCmd::Mouse {
            kind: if down { "mousePressed" } else { "mouseReleased" },
            x,
            y,
            button: "left",
            delta_y: 0.0,
            click_count: 1,
        });
    }

    pub fn mouse_wheel(&self, x: f64, y: f64, delta_y: f64) {
        let _ = self.cmd_tx.send(WebCmd::Mouse {
            kind: "mouseWheel",
            x,
            y,
            button: "none",
            delta_y,
            click_count: 0,
        });
    }

    pub fn key_event(&self, down: bool, text: String, key: String, code: String, vk: i32, modifiers: i32) {
        let _ = self.cmd_tx.send(WebCmd::Key {
            kind: if down { "keyDown" } else { "keyUp" },
            text,
            key,
            code,
            vk,
            modifiers,
        });
    }
}

impl Drop for WebView {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(WebCmd::Quit);
        if let Ok(mut g) = self.child.lock() {
            if let Some(mut c) = g.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        let _ = std::fs::remove_dir_all(&self.user_data_dir);
    }
}

fn run_cdp_loop(
    stderr: std::process::ChildStderr,
    init_w: u32,
    init_h: u32,
    frame_out: Arc<Mutex<Option<WebFrame>>>,
    url_out: Arc<Mutex<String>>,
    cmd_rx: mpsc::Receiver<WebCmd>,
    proxy: EventLoopProxy<AppEvent>,
) {
    let mut ws_url = String::new();
    let reader = BufReader::new(stderr);
    for line in reader.lines().map_while(Result::ok) {
        if let Some(pos) = line.find("DevTools listening on ") {
            ws_url = line[pos + "DevTools listening on ".len()..].trim().to_string();
            break;
        }
    }
    if ws_url.is_empty() {
        return;
    }

    let Ok((mut ws, _)) = connect(&ws_url) else {
        return;
    };
    if let tungstenite::stream::MaybeTlsStream::Plain(ref s) = ws.get_ref() {
        let _ = s.set_nonblocking(true);
    }

    let mut next_id: u64 = 1;
    let mut send_cdp = |ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
                        session_id: Option<&str>,
                        method: &str,
                        params: Value|
     -> u64 {
        let id = next_id;
        next_id += 1;
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(sid) = session_id {
            msg["sessionId"] = json!(sid);
        }
        let _ = ws.send(Message::Text(msg.to_string().into()));
        id
    };

    let get_targets_id = send_cdp(&mut ws, None, "Target.getTargets", json!({}));
    let mut page_session: Option<String> = None;
    let mut seq: u64 = 0;

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                WebCmd::Quit => return,
                WebCmd::Navigate(u) => {
                    if let Some(ref sid) = page_session {
                        send_cdp(&mut ws, Some(sid), "Page.navigate", json!({ "url": u }));
                    }
                }
                WebCmd::Back => {
                    if let Some(ref sid) = page_session {
                        send_cdp(
                            &mut ws,
                            Some(sid),
                            "Runtime.evaluate",
                            json!({ "expression": "history.back()" }),
                        );
                    }
                }
                WebCmd::Reload => {
                    if let Some(ref sid) = page_session {
                        send_cdp(&mut ws, Some(sid), "Page.reload", json!({}));
                    }
                }
                WebCmd::Resize(w, h) => {
                    if let Some(ref sid) = page_session {
                        send_cdp(
                            &mut ws,
                            Some(sid),
                            "Emulation.setDeviceMetricsOverride",
                            json!({
                                "width": w,
                                "height": h,
                                "deviceScaleFactor": 1,
                                "mobile": false
                            }),
                        );
                        send_cdp(
                            &mut ws,
                            Some(sid),
                            "Page.startScreencast",
                            json!({
                                "format": "png",
                                "everyNthFrame": 1,
                                "maxWidth": w,
                                "maxHeight": h
                            }),
                        );
                    }
                }
                WebCmd::Mouse {
                    kind,
                    x,
                    y,
                    button,
                    delta_y,
                    click_count,
                } => {
                    if let Some(ref sid) = page_session {
                        let mut p = json!({
                            "type": kind,
                            "x": x,
                            "y": y,
                            "button": button,
                            "clickCount": click_count,
                        });
                        if kind == "mouseWheel" {
                            p["deltaX"] = json!(0);
                            p["deltaY"] = json!(delta_y);
                        }
                        send_cdp(&mut ws, Some(sid), "Input.dispatchMouseEvent", p);
                    }
                }
                WebCmd::Key {
                    kind,
                    text,
                    key,
                    code,
                    vk,
                    modifiers,
                } => {
                    if let Some(ref sid) = page_session {
                        let mut p = json!({
                            "type": kind,
                            "key": key,
                            "code": code,
                            "windowsVirtualKeyCode": vk,
                            "modifiers": modifiers,
                        });
                        if !text.is_empty() && kind == "keyDown" {
                            p["text"] = json!(text);
                            p["unmodifiedText"] = json!(text);
                        }
                        send_cdp(&mut ws, Some(sid), "Input.dispatchKeyEvent", p);
                    }
                }
            }
        }

        match ws.read() {
            Ok(Message::Text(txt)) => {
                if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                    if val.get("id").and_then(|v| v.as_u64()) == Some(get_targets_id) {
                        if let Some(infos) = val.pointer("/result/targetInfos").and_then(|v| v.as_array()) {
                            if let Some(tid) = infos
                                .iter()
                                .find(|t| t.get("type").and_then(|v| v.as_str()) == Some("page"))
                                .and_then(|t| t.get("targetId").and_then(|v| v.as_str()))
                            {
                                send_cdp(
                                    &mut ws,
                                    None,
                                    "Target.attachToTarget",
                                    json!({ "targetId": tid, "flatten": true }),
                                );
                            }
                        }
                    } else if let Some(sid) = val.pointer("/result/sessionId").and_then(|v| v.as_str()) {
                        if page_session.is_none() {
                            page_session = Some(sid.to_string());
                            send_cdp(&mut ws, Some(sid), "Page.enable", json!({}));
                            send_cdp(
                                &mut ws,
                                Some(sid),
                                "Page.startScreencast",
                                json!({
                                    "format": "png",
                                    "everyNthFrame": 1,
                                    "maxWidth": init_w,
                                    "maxHeight": init_h
                                }),
                            );
                        }
                    } else if val.get("method").and_then(|v| v.as_str()) == Some("Page.screencastFrame") {
                        if let Some(sid) = page_session.as_deref() {
                            if let Some(frame_sid) = val.pointer("/params/sessionId").and_then(|v| v.as_i64()) {
                                send_cdp(
                                    &mut ws,
                                    Some(sid),
                                    "Page.screencastFrameAck",
                                    json!({ "sessionId": frame_sid }),
                                );
                            }
                        }
                        if let Some(b64) = val.pointer("/params/data").and_then(|v| v.as_str()) {
                            if let Ok(png_bytes) = base64::engine::general_purpose::STANDARD.decode(b64) {
                                if let Ok(img) = image::load_from_memory(&png_bytes) {
                                    let rgba = img.to_rgba8();
                                    let (fw, fh) = rgba.dimensions();
                                    seq += 1;
                                    if let Ok(mut g) = frame_out.lock() {
                                        *g = Some(WebFrame {
                                            width: fw,
                                            height: fh,
                                            rgba: Arc::new(rgba.into_raw()),
                                            seq,
                                        });
                                    }
                                    let _ = proxy.send_event(AppEvent::Wakeup(PaneId(0)));
                                }
                            }
                        }
                    } else if val.get("method").and_then(|v| v.as_str()) == Some("Page.frameNavigated") {
                        if let Some(u) = val.pointer("/params/frame/url").and_then(|v| v.as_str()) {
                            if !u.starts_with("about:") {
                                if let Ok(mut g) = url_out.lock() {
                                    *g = u.to_string();
                                }
                            }
                        }
                    }
                }
            }
            Ok(Message::Close(_)) => break,
            Err(tungstenite::Error::Io(ref e)) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
            Err(_) => break,
            _ => {}
        }
    }
}
