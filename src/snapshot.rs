//! Offscreen rendering: draws the app with wgpu into a PNG without opening a window.
//! Used for `hush --snapshot` and the README screenshots.

use std::path::Path;
use std::time::{Duration, Instant};

use egui_kittest::Harness;

use crate::backend::{self, demo};
use crate::model::Event;
use crate::ui::{time::Clock, HushApp, LinkState, Screen};

pub const SIZE: egui::Vec2 = egui::Vec2::new(1100.0, 700.0);

/// Scenes built from the demo data.
pub const SCENES: &[&str] = &["link", "link-expired", "chats", "conversation", "group", "settings"];

pub fn demo_app(scene: &str) -> Option<HushApp> {
    let mut app = HushApp::new(backend::detached()).with_clock(Clock::fixed(demo::BASE + 6 * 3_600_000));
    app.device_name = "hush on my-laptop".into();
    match scene {
        "link" => app.screen = Screen::Link(LinkState::showing(demo::DEMO_LINK_URL.into())),
        "link-expired" => app.screen = Screen::Link(LinkState::Failed("The phone did not scan the code in time.".into())),
        "chats" | "conversation" | "group" | "settings" => {
            app.apply(Event::Ready { own_name: Some("You".into()) });
            app.apply(Event::Connection(crate::model::Connection::Online));
            app.apply(Event::Chats(demo::chats()));
            let chat = match scene {
                "conversation" => Some(demo::ada()),
                "group" | "settings" => Some(demo::climbing()),
                _ => None,
            };
            if let Some(chat) = chat {
                app.open_chat(chat.clone());
                app.apply(Event::History { messages: demo::history(&chat), chat });
                app.apply(Event::Attachment { key: "demo-photo".into(), image: Ok(demo::photo()) });
                if scene == "conversation" {
                    app.draft_mut(&demo::ada()).push_str("Bringing croissants too");
                }
            }
            app.settings_open = scene == "settings";
        }
        _ => return None,
    }
    Some(app)
}

/// One provider for the whole process: enumerating system fonts from several
/// threads at once crashes inside the Windows font APIs.
fn system_fonts() -> std::sync::Arc<egui_system_font_provider::SystemFontProvider> {
    static FONTS: std::sync::OnceLock<std::sync::Arc<egui_system_font_provider::SystemFontProvider>> =
        std::sync::OnceLock::new();
    FONTS.get_or_init(|| std::sync::Arc::new(egui_system_font_provider::SystemFontProvider::new())).clone()
}

pub fn harness(app: HushApp, dark: bool) -> Harness<'static, HushApp> {
    Harness::builder()
        .with_size(SIZE)
        .with_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light })
        // Same fallback the native window gets from eframe: emoji and other scripts
        // come from the operating system's fonts.
        .with_context_setup(|ctx| ctx.add_font_provider(system_fonts()))
        .wgpu()
        // Through `eframe::App`, like the native window: the app gets the whole surface.
        .build_eframe(move |cc| {
            crate::ui::theme::install(&cc.egui_ctx);
            app
        })
}

pub fn render(app: HushApp, dark: bool, out: &Path) -> Result<(), String> {
    let mut h = harness(app, dark);
    h.run_steps(6);
    save(&mut h, out)
}

fn save(h: &mut Harness<'static, HushApp>, out: &Path) -> Result<(), String> {
    let image = h.render()?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    image.save(out).map_err(|e| e.to_string())
}

/// Starts the real Signal backend on a throw-away in-memory database, waits for
/// the provisioning service to hand out one link, renders the QR screen and stops.
/// It never completes a link and makes exactly one provisioning request.
pub fn render_live_link(out: &Path, timeout: Duration) -> Result<(), String> {
    let backend = backend::signal::spawn(backend::signal::Config {
        database: backend::signal::Database::Memory,
    });
    let mut app = HushApp::new(backend);
    app.device_name = "hush on my-laptop".into();
    let mut h = harness(app, true);
    let start = Instant::now();
    while !h.state().showing_qr() {
        if let Screen::Link(LinkState::Failed(reason)) | Screen::Fatal(reason) = &h.state().screen {
            return Err(reason.clone());
        }
        if start.elapsed() > timeout {
            return Err("timed out waiting for a provisioning link".into());
        }
        std::thread::sleep(Duration::from_millis(100));
        h.step();
    }
    h.run_steps(4);
    save(&mut h, out)
}
