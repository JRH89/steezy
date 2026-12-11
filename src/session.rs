#[cfg(unix)]
mod unix_impl {
use crate::kitty_gfx::KittyGfxScanner;
use crate::terminal::{AppEvent, EventProxy, Osc133Scanner, TermSize};
use crate::pane::PaneId;
use alacritty_terminal::event::WindowSize;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::tty::{self, ChildEvent, EventedPty, EventedReadWrite};
use alacritty_terminal::vte::ansi::Processor;
use polling::{Event as PollEvent, Events as PollEvents, PollMode, Poller};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Arc;
use winit::event_loop::EventLoopProxy;

const TAG_INPUT: u8 = 0x01;
const TAG_RESIZE: u8 = 0x02;
const TAG_OUTPUT: u8 = 0x10;
const TAG_EXITED: u8 = 0x11;

pub fn sessions_dir() -> PathBuf {
    dirs::state_dir()
        .or_else(dirs::data_local_dir)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("steezy")
        .join("sessions")
}

pub fn socket_path(name: &str) -> PathBuf {
    let clean: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .collect();
    sessions_dir().join(format!("{clean}.sock"))
}

pub fn list_sessions() -> Vec<String> {
    let dir = sessions_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().and_then(|s| s.to_str()) == Some("sock") {
            if UnixStream::connect(&path).is_ok() {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    out.push(stem.to_string());
                }
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    out.sort();
    out
}

pub fn write_frame(stream: &mut impl Write, tag: u8, payload: &[u8]) -> std::io::Result<()> {
    let len = (payload.len() as u32).to_le_bytes();
    stream.write_all(&[tag])?;
    stream.write_all(&len)?;
    if !payload.is_empty() {
        stream.write_all(payload)?;
    }
    stream.flush()
}

pub fn read_frame(stream: &mut impl Read) -> std::io::Result<(u8, Vec<u8>)> {
    let mut hdr = [0u8; 5];
    stream.read_exact(&mut hdr)?;
    let tag = hdr[0];
    let len = u32::from_le_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
    if len > 16 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut payload = vec![0u8; len];
    if len > 0 {
        stream.read_exact(&mut payload)?;
    }
    Ok((tag, payload))
}

/// Run a headless persistent PTY session daemon listening on `socket_path(name)`.
pub fn run_daemon(
    name: &str,
    shell: Option<&str>,
    working_dir: Option<&std::path::Path>,
) -> std::io::Result<()> {
    let dir = sessions_dir();
    std::fs::create_dir_all(&dir)?;
    let sock = socket_path(name);
    if sock.exists() {
        if UnixStream::connect(&sock).is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                format!("session '{name}' is already running"),
            ));
        }
        let _ = std::fs::remove_file(&sock);
    }

    let listener = UnixListener::bind(&sock)?;
    listener.set_nonblocking(true)?;

    let mut tty_opts = tty::Options::default();
    tty_opts
        .env
        .entry("TERM".to_string())
        .or_insert_with(|| "xterm-256color".to_string());
    tty_opts
        .env
        .entry("COLORTERM".to_string())
        .or_insert_with(|| "truecolor".to_string());
    tty_opts
        .env
        .entry("TERM_PROGRAM".to_string())
        .or_insert_with(|| "steezy".to_string());
    tty_opts
        .env
        .entry("TERM_PROGRAM_VERSION".to_string())
        .or_insert_with(|| env!("CARGO_PKG_VERSION").to_string());
    tty_opts
        .env
        .entry("STEEZY".to_string())
        .or_insert_with(|| "1".to_string());
    if let Some(d) = working_dir {
        tty_opts.working_directory = Some(d.to_path_buf());
    }
    if let Some(sh) = shell {
        tty_opts.shell = Some(tty::Shell::new(sh.to_string(), Vec::new()));
    } else if let Ok(sh) = std::env::var("SHELL") {
        tty_opts.shell = Some(tty::Shell::new(sh, Vec::new()));
    }

    let win_size = WindowSize {
        num_lines: 24,
        num_cols: 80,
        cell_width: 9,
        cell_height: 18,
    };
    let mut pty = tty::new(&tty_opts, win_size, 1)?;
    let poller = Arc::new(Poller::new()?);
    unsafe {
        pty.register(&poller, PollEvent::readable(0), PollMode::Level)?;
    }

    let mut clients: Vec<UnixStream> = Vec::new();
    let mut ring: VecDeque<u8> = VecDeque::with_capacity(65536);
    let mut buf = [0u8; 16384];
    let mut events = PollEvents::new();

    log::info!("steezy daemon '{}' listening at {:?}", name, sock);

    loop {
        while let Ok((mut client, _)) = listener.accept() {
            let replay: Vec<u8> = ring.iter().copied().collect();
            if !replay.is_empty() {
                let _ = write_frame(&mut client, TAG_OUTPUT, &replay);
            }
            let _ = client.set_nonblocking(true);
            clients.push(client);
        }

        // Read client frames
        let mut i = 0;
        while i < clients.len() {
            let mut drop_client = false;
            loop {
                match read_frame(&mut clients[i]) {
                    Ok((TAG_INPUT, data)) => {
                        let _ = pty.writer().write_all(&data);
                        let _ = pty.writer().flush();
                    }
                    Ok((TAG_RESIZE, data)) if data.len() == 8 => {
                        let cols = u16::from_le_bytes([data[0], data[1]]);
                        let rows = u16::from_le_bytes([data[2], data[3]]);
                        let cw = u16::from_le_bytes([data[4], data[5]]);
                        let ch = u16::from_le_bytes([data[6], data[7]]);
                        use alacritty_terminal::event::OnResize;
                        pty.on_resize(WindowSize {
                            num_cols: cols,
                            num_lines: rows,
                            cell_width: cw,
                            cell_height: ch,
                        });
                    }
                    Ok(_) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => {
                        drop_client = true;
                        break;
                    }
                }
            }
            if drop_client {
                clients.swap_remove(i);
            } else {
                i += 1;
            }
        }

        // Read PTY output
        loop {
            match pty.reader().read(&mut buf) {
                Ok(0) => {
                    for c in &mut clients {
                        let _ = write_frame(c, TAG_EXITED, &[]);
                    }
                    let _ = std::fs::remove_file(&sock);
                    return Ok(());
                }
                Ok(n) => {
                    for &b in &buf[..n] {
                        if ring.len() >= 65536 {
                            ring.pop_front();
                        }
                        ring.push_back(b);
                    }
                    clients.retain_mut(|c| write_frame(c, TAG_OUTPUT, &buf[..n]).is_ok());
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => {
                    let _ = std::fs::remove_file(&sock);
                    return Ok(());
                }
            }
        }

        if let Some(ChildEvent::Exited(_)) = pty.next_child_event() {
            for c in &mut clients {
                let _ = write_frame(c, TAG_EXITED, &[]);
            }
            let _ = std::fs::remove_file(&sock);
            return Ok(());
        }

        events.clear();
        let _ = poller.wait(&mut events, Some(std::time::Duration::from_millis(25)));
    }
}

/// Attach a `TerminalPane`-compatible stream client to a running daemon session.
pub fn attach_session_stream(
    name: &str,
    id: PaneId,
    size: TermSize,
    scrollback_lines: usize,
    proxy: EventLoopProxy<AppEvent>,
) -> std::io::Result<(
    Arc<FairMutex<Term<EventProxy>>>,
    std::sync::mpsc::Sender<crate::terminal::PtyMsg>,
    Arc<Poller>,
)> {
    let sock = socket_path(name);
    let mut stream_read = UnixStream::connect(&sock)?;
    let mut stream_write = stream_read.try_clone()?;

    let term_config = TermConfig {
        scrolling_history: scrollback_lines,
        ..TermConfig::default()
    };
    let listener = EventProxy {
        pane_id: id,
        proxy: proxy.clone(),
    };
    let term = Arc::new(FairMutex::new(Term::new(term_config, &size, listener)));

    let (tx, rx) = std::sync::mpsc::channel::<crate::terminal::PtyMsg>();
    let poller = Arc::new(Poller::new()?);

    // Writer thread
    std::thread::Builder::new()
        .name(format!("steezy-sess-tx-{}", id.0))
        .spawn(move || {
            while let Ok(msg) = rx.recv() {
                match msg {
                    crate::terminal::PtyMsg::Input(bytes) => {
                        if write_frame(&mut stream_write, TAG_INPUT, &bytes).is_err() {
                            break;
                        }
                    }
                    crate::terminal::PtyMsg::Resize(ws) => {
                        let mut payload = Vec::with_capacity(8);
                        payload.extend_from_slice(&ws.num_cols.to_le_bytes());
                        payload.extend_from_slice(&ws.num_lines.to_le_bytes());
                        payload.extend_from_slice(&ws.cell_width.to_le_bytes());
                        payload.extend_from_slice(&ws.cell_height.to_le_bytes());
                        if write_frame(&mut stream_write, TAG_RESIZE, &payload).is_err() {
                            break;
                        }
                    }
                }
            }
        })?;

    // Reader thread
    let term_rx = term.clone();
    std::thread::Builder::new()
        .name(format!("steezy-sess-rx-{}", id.0))
        .spawn(move || {
            let mut processor: Processor = Processor::new();
            let mut osc_scanner = Osc133Scanner::default();
            let mut gfx_scanner = KittyGfxScanner::default();
            loop {
                match read_frame(&mut stream_read) {
                    Ok((TAG_OUTPUT, data)) => {
                        for ev in osc_scanner.feed(&data) {
                            match ev {
                                crate::terminal::OscScanEvent::Osc133(marker, arg) => {
                                    let _ = proxy.send_event(AppEvent::Osc133(id, marker, arg));
                                }
                                crate::terminal::OscScanEvent::Osc999(act) => {
                                    let _ = proxy.send_event(AppEvent::Osc999(id, act));
                                }
                                crate::terminal::OscScanEvent::OscExtra(extra) => {
                                    let _ = proxy.send_event(AppEvent::OscExtra(id, extra));
                                }
                            }
                        }
                        for ev in gfx_scanner.feed(&data) {
                            let _ = proxy.send_event(AppEvent::KittyGfx(id, ev));
                        }
                        let mut t = term_rx.lock();
                        processor.advance(&mut *t, &data);
                        let _ = proxy.send_event(AppEvent::Wakeup(id));
                    }
                    Ok((TAG_EXITED, _)) | Err(_) => {
                        let _ = proxy.send_event(AppEvent::Exit(id));
                        return;
                    }
                    Ok(_) => {}
                }
            }
        })?;

    Ok((term, tx, poller))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_roundtrip_over_unix_socket() {
        let (mut a, mut b) = UnixStream::pair().unwrap();
        write_frame(&mut a, TAG_INPUT, b"hello steezy").unwrap();
        let (tag, payload) = read_frame(&mut b).unwrap();
        assert_eq!(tag, TAG_INPUT);
        assert_eq!(payload, b"hello steezy");
    }
}
}

#[cfg(unix)]
pub use unix_impl::*;

#[cfg(not(unix))]
mod windows_stub {
    use crate::pane::PaneId;
    use crate::terminal::{AppEvent, EventProxy, PtyMsg, TermSize};
    use alacritty_terminal::sync::FairMutex;
    use alacritty_terminal::term::Term;
    use polling::Poller;
    use std::path::PathBuf;
    use std::sync::mpsc::Sender;
    use std::sync::Arc;
    use winit::event_loop::EventLoopProxy;

    pub fn socket_path(_name: &str) -> PathBuf {
        PathBuf::new()
    }
    pub fn list_sessions() -> Vec<String> {
        Vec::new()
    }
    pub fn run_daemon(
        _name: &str,
        _shell: Option<&str>,
        _working_dir: Option<&std::path::Path>,
    ) -> std::io::Result<()> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "session daemon requires Unix sockets",
        ))
    }
    pub fn attach_session_stream(
        _name: &str,
        _id: PaneId,
        _size: TermSize,
        _scrollback_lines: usize,
        _proxy: EventLoopProxy<AppEvent>,
    ) -> std::io::Result<(Arc<FairMutex<Term<EventProxy>>>, Sender<PtyMsg>, Arc<Poller>)> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "session attach requires Unix sockets",
        ))
    }
}

#[cfg(not(unix))]
pub use windows_stub::*;
