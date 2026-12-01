// No console window for the release build on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Mutex;

use hush::backend::{self, signal};
use hush::model::Event;
use hush::platform;
use hush::ui::HushApp;

const HELP: &str = "\
hush - native desktop client for Signal (linked device)

USAGE:
    hush                     start the app
    hush --demo              start with made-up conversations, no account, no network
    hush --reset             delete the local database and its key (then unlink on the phone)
    hush --system-titlebar   use the operating system's title bar instead of hush's own
    hush --snapshot OUT.png [--scene NAME] [--background NAME] [--live] [--light]
                             render a screen offscreen to a PNG, without a window.
                             scenes: link, link-expired, chats, conversation, group,
                             settings (demo data). backgrounds: mist, coast, lake,
                             gradient, plain.
                             --live with --scene link asks Signal for one real
                             linking code and draws it; it never completes a link.
    hush --version
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    if has("--help") || has("-h") {
        print!("{HELP}");
        return;
    }
    if has("--version") {
        println!("hush {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let data_dir = hush::data_dir();
    init_logging(data_dir.as_ref(), has("--snapshot"));

    if let Some(out) = value("--snapshot") {
        std::process::exit(snapshot(&PathBuf::from(out), value("--scene"), value("--background"), has("--live"), has("--light")));
    }

    if has("--reset") {
        std::process::exit(reset(data_dir));
    }

    let prefs_path = data_dir.as_ref().map(|d| d.join("appearance.txt"));
    let backend = if has("--demo") {
        backend::demo::spawn(!has("--demo-unlinked"))
    } else {
        real_backend(data_dir)
    };

    let custom_chrome = !has("--system-titlebar");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("hush")
            .with_app_id("hush")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([760.0, 520.0])
            .with_decorations(!custom_chrome),
        ..Default::default()
    };
    let result = eframe::run_native(
        "hush",
        options,
        Box::new(move |cc| {
            hush::ui::theme::install(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            backend.set_waker(std::sync::Arc::new(move || ctx.request_repaint()));
            let mut app = HushApp::new(backend)
                .with_notifier(Box::new(platform::Desktop))
                .with_prefs_file(prefs_path);
            app.custom_chrome = custom_chrome;
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = result {
        tracing::error!(error = %e, "window failed");
        eprintln!("hush: {e}");
        std::process::exit(1);
    }
}

fn real_backend(data_dir: Option<PathBuf>) -> backend::BackendHandle {
    let fail = |reason: String| {
        let (handle, sink, _) = backend::channel();
        sink.send(Event::Fatal(reason));
        handle
    };
    let Some(dir) = data_dir else {
        return fail("Could not find a data directory for this user.".into());
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return fail(format!("Could not create {}: {e}", dir.display()));
    }
    let path = dir.join(hush::DATABASE_FILE);
    match hush::secrets::load_or_create(path.exists()) {
        Ok(key) => signal::spawn(signal::Config {
            database: signal::Database::File { path, key },
        }),
        Err(e) => fail(e.to_string()),
    }
}

fn reset(data_dir: Option<PathBuf>) -> i32 {
    let Some(dir) = data_dir else { return 1 };
    for suffix in ["", "-wal", "-shm"] {
        let p = dir.join(format!("{}{suffix}", hush::DATABASE_FILE));
        if p.exists() {
            if let Err(e) = std::fs::remove_file(&p) {
                eprintln!("could not delete {}: {e}", p.display());
                return 1;
            }
        }
    }
    if let Err(e) = hush::secrets::forget() {
        eprintln!("{e}");
        return 1;
    }
    println!("Local data deleted. Remove \"hush\" under Linked devices on your phone too.");
    0
}

#[cfg(feature = "snapshot")]
fn snapshot(out: &std::path::Path, scene: Option<String>, background: Option<String>, live: bool, light: bool) -> i32 {
    let scene = scene.unwrap_or_else(|| "chats".into());
    let result = if live {
        if scene != "link" {
            eprintln!("--live only works with --scene link");
            return 2;
        }
        hush::snapshot::render_live_link(out, std::time::Duration::from_secs(45))
    } else {
        match hush::snapshot::demo_app(&scene) {
            Some(mut app) => {
                if let Some(b) = background.as_deref() {
                    match hush::ui::glass::Background::from_key(b) {
                        Some(b) => app.prefs.background = b,
                        None => {
                            eprintln!("unknown background {b:?}; try mist, coast, lake, gradient or plain");
                            return 2;
                        }
                    }
                }
                hush::snapshot::render(app, !light, out)
            }
            None => Err(format!("unknown scene {scene:?}; try one of {:?}", hush::snapshot::SCENES)),
        }
    };
    match result {
        Ok(()) => {
            println!("wrote {}", out.display());
            0
        }
        Err(e) => {
            eprintln!("snapshot failed: {e}");
            1
        }
    }
}

#[cfg(not(feature = "snapshot"))]
fn snapshot(_: &std::path::Path, _: Option<String>, _: Option<String>, _: bool, _: bool) -> i32 {
    eprintln!("this build has no snapshot support (feature \"snapshot\")");
    2
}

/// Logs go to `hush.log` in the data directory (stderr for snapshots).
/// Dependencies are capped at `warn`: some of them log message metadata at debug level.
fn init_logging(data_dir: Option<&PathBuf>, to_stderr: bool) {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_env("HUSH_LOG").unwrap_or_else(|_| EnvFilter::new("warn,hush=info,wgpu_hal=error,wgpu_core=error,egui_wgpu=error,naga=error"));
    let builder = tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false);
    if to_stderr {
        builder.with_writer(std::io::stderr).init();
        return;
    }
    let file = data_dir.and_then(|d| {
        std::fs::create_dir_all(d).ok()?;
        std::fs::OpenOptions::new().create(true).append(true).open(d.join("hush.log")).ok()
    });
    match file {
        Some(f) => builder.with_writer(Mutex::new(f)).init(),
        None => builder.with_writer(std::io::stderr).init(),
    }
}
