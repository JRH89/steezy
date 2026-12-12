mod app;
mod arcade;
mod banner;
mod clip;
mod blocks;
mod browser;
mod cmd_fx;
mod config;
mod editor;
mod hive_link;
mod hivemind;
mod kitty_gfx;
mod media;
mod palette;
mod pane;
mod renderer;
mod search;
mod session;
mod smart_install;
mod terminal;
mod web_view;

use app::App;
use config::Config;
use std::path::PathBuf;
use terminal::AppEvent;
use winit::event_loop::EventLoop;

struct CliArgs {
    working_dir: Option<PathBuf>,
    initial_cmd: Option<Vec<String>>,
    app_id: Option<String>,
    edit_file: Option<PathBuf>,
    edit_scratch: bool,
    browse_url: Option<String>,
    play_video: Option<String>,
    daemon_name: Option<String>,
    attach_name: Option<String>,
    list_sessions: bool,
    list_shaders: bool,
    show_version: bool,
}

fn parse_args() -> CliArgs {
    let mut raw_args = std::env::args();
    let argv0 = raw_args.next().unwrap_or_default();
    let invoked_as_stz = PathBuf::from(&argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s == "stz");
    let mut args = raw_args;
    let mut working_dir = None;
    let mut initial_cmd = None;
    let mut app_id = None;
    let mut edit_file = None;
    let mut edit_scratch = invoked_as_stz;
    let mut browse_url = None;
    let mut play_video = None;
    let mut daemon_name = None;
    let mut attach_name = None;
    let mut list_sessions = false;
    let mut list_shaders = false;
    let mut show_version = false;
    while let Some(arg) = args.next() {
        if let Some(dir) = arg.strip_prefix("--dir=") {
            working_dir = Some(PathBuf::from(dir));
        } else if arg == "--dir" {
            if let Some(dir) = args.next() {
                working_dir = Some(PathBuf::from(dir));
            }
        } else if let Some(file) = arg.strip_prefix("--edit=") {
            edit_file = Some(PathBuf::from(file));
        } else if arg == "--edit" || arg == "edit" {
            if let Some(file) = args.next() {
                edit_file = Some(PathBuf::from(file));
            } else {
                edit_scratch = true;
            }
        } else if let Some(url) = arg.strip_prefix("--browse=") {
            browse_url = Some(url.to_string());
        } else if arg == "--browse" {
            browse_url = args.next();
        } else if let Some(path) = arg.strip_prefix("--play=") {
            play_video = Some(path.to_string());
        } else if arg == "--play" {
            play_video = args.next();
        } else if arg == "--sessions" {
            list_sessions = true;
        } else if arg == "--list-shaders" {
            list_shaders = true;
        } else if arg == "--version" || arg == "-V" {
            show_version = true;
        } else if let Some(name) = arg.strip_prefix("--daemon=") {
            daemon_name = Some(name.to_string());
        } else if arg == "--daemon" {
            daemon_name = args.next();
        } else if let Some(name) = arg.strip_prefix("--attach=") {
            attach_name = Some(name.to_string());
        } else if arg == "--attach" {
            attach_name = args.next();
        } else if let Some(name) = arg.strip_prefix("--session=") {
            ensure_session_daemon(&name, working_dir.as_deref());
            attach_name = Some(name.to_string());
        } else if arg == "--session" {
            if let Some(name) = args.next() {
                ensure_session_daemon(&name, working_dir.as_deref());
                attach_name = Some(name);
            }
        } else if let Some(id) = arg.strip_prefix("--app-id=") {
            if !id.is_empty() {
                app_id = Some(id.to_string());
            }
        } else if arg == "--app-id" {
            if let Some(id) = args.next() {
                if !id.is_empty() {
                    app_id = Some(id);
                }
            }
        } else if arg == "-e" || arg == "--" {
            let rest: Vec<String> = args.collect();
            if !rest.is_empty() {
                initial_cmd = Some(rest);
            }
            break;
        } else if invoked_as_stz && edit_file.is_none() && !arg.starts_with('-') {
            edit_file = Some(PathBuf::from(arg));
        }
    }
    CliArgs {
        working_dir,
        initial_cmd,
        app_id,
        edit_file,
        edit_scratch,
        browse_url,
        play_video,
        daemon_name,
        attach_name,
        list_sessions,
        list_shaders,
        show_version,
    }
}

#[cfg(unix)]
fn ensure_session_daemon(name: &str, working_dir: Option<&std::path::Path>) {
    let sock = session::socket_path(name);
    if std::os::unix::net::UnixStream::connect(&sock).is_ok() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--daemon").arg(name);
        if let Some(dir) = working_dir {
            cmd.arg("--dir").arg(dir);
        }
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if cmd.spawn().is_ok() {
            for _ in 0..40 {
                if std::os::unix::net::UnixStream::connect(&sock).is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
    }
}

#[cfg(not(unix))]
fn ensure_session_daemon(_name: &str, _working_dir: Option<&std::path::Path>) {}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let cli = parse_args();
    let config = Config::load();

    if cli.show_version {
        println!("steezy {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    if cli.list_shaders {
        for preset in config::ShaderPreset::ALL {
            println!("{}", preset.label());
        }
        return;
    }

    if cli.list_sessions {
        let sessions = session::list_sessions();
        if sessions.is_empty() {
            println!("No active steezy sessions.");
        } else {
            for s in sessions {
                println!("{s}");
            }
        }
        return;
    }

    if let Some(name) = cli.daemon_name {
        if let Err(e) = session::run_daemon(&name, config.shell.as_deref(), cli.working_dir.as_deref()) {
            eprintln!("steezy daemon error: {e}");
            std::process::exit(1);
        }
        return;
    }

    let event_loop = EventLoop::<AppEvent>::with_user_event()
        .build()
        .expect("create winit event loop");
    let proxy = event_loop.create_proxy();
    let mut app = App::new(
        proxy,
        config,
        cli.working_dir,
        cli.initial_cmd,
        cli.app_id,
        cli.attach_name,
        cli.edit_file,
        cli.edit_scratch,
        cli.browse_url,
        cli.play_video,
    );
    if let Err(e) = event_loop.run_app(&mut app) {
        log::error!("steezy event loop exited with error: {e}");
    }
}
