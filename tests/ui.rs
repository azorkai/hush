//! UI tests on demo data, rendered offscreen with wgpu. No window, no network.
//!
//! Reference images live in `tests/snapshots/`. Regenerate them after an intended
//! visual change with `UPDATE_SNAPSHOTS=1 cargo test --test ui`.

use egui_kittest::kittest::Queryable;
use hush::backend::{self, demo};
use hush::model::{ChatId, Command, Event};
use hush::snapshot::{demo_app, harness};
use hush::ui::{time::Clock, HushApp};

/// Rendering tests run one at a time: parallel harnesses with the system font
/// fallback crash intermittently inside the Windows font stack.
static RENDER: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn render_lock() -> std::sync::MutexGuard<'static, ()> {
    RENDER.lock().unwrap_or_else(|e| e.into_inner())
}

fn snapshot_options() -> egui_kittest::SnapshotOptions {
    // Small tolerance: text anti-aliasing differs slightly between GPUs and drivers.
    egui_kittest::SnapshotOptions::new().threshold(1.2).max_failed_pixels(400)
}

fn check(scene: &str, dark: bool) {
    let _guard = render_lock();
    let app = demo_app(scene).expect("known scene");
    let mut h = harness(app, dark);
    h.run_steps(6);
    let name = format!("{}_{}", scene.replace('-', "_"), if dark { "dark" } else { "light" });
    h.snapshot_options(&name, &snapshot_options());
}

#[test]
#[cfg_attr(not(windows), ignore = "reference images are rendered on Windows fonts")]
fn link_screen() {
    check("link", true);
}

#[test]
#[cfg_attr(not(windows), ignore = "reference images are rendered on Windows fonts")]
fn link_screen_light() {
    check("link", false);
}

#[test]
#[cfg_attr(not(windows), ignore = "reference images are rendered on Windows fonts")]
fn link_expired() {
    check("link-expired", true);
}

#[test]
#[cfg_attr(not(windows), ignore = "reference images are rendered on Windows fonts")]
fn chat_list() {
    check("chats", true);
}

#[test]
#[cfg_attr(not(windows), ignore = "reference images are rendered on Windows fonts")]
fn conversation_dark() {
    check("conversation", true);
}

#[test]
#[cfg_attr(not(windows), ignore = "reference images are rendered on Windows fonts")]
fn conversation_light() {
    check("conversation", false);
}

#[test]
#[cfg_attr(not(windows), ignore = "reference images are rendered on Windows fonts")]
fn group_with_image() {
    check("group", true);
}

#[test]
#[cfg_attr(not(windows), ignore = "reference images are rendered on Windows fonts")]
fn appearance_popover() {
    check("settings", false);
}

#[test]
fn picking_a_background_in_the_popover_switches_it() {
    let _guard = render_lock();
    let mut h = harness(demo_app("settings").unwrap(), false);
    h.run_steps(2);
    assert_eq!(h.state().prefs.background, hush::ui::glass::Background::Mist);
    h.get_by_label("Coast").click();
    h.run_steps(2);
    assert_eq!(h.state().prefs.background, hush::ui::glass::Background::Coast);
    assert!(h.state().settings_open, "a pick keeps the popover open");
}

/// A detached-but-observable app: we keep the command receiver to see what the UI asks for.
fn observed_app() -> (HushApp, tokio::sync::mpsc::UnboundedReceiver<Command>) {
    let (handle, _sink, commands) = backend::channel();
    let mut app = HushApp::new(handle).with_clock(Clock::fixed(demo::BASE + 6 * 3_600_000));
    app.apply(Event::Ready { own_name: None });
    app.apply(Event::Connection(hush::model::Connection::Online));
    app.apply(Event::Chats(demo::chats()));
    (app, commands)
}

fn drain(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Command>) -> Vec<Command> {
    let mut out = Vec::new();
    while let Ok(c) = rx.try_recv() {
        out.push(c);
    }
    out
}

#[test]
fn clicking_a_chat_opens_it() {
    let _guard = render_lock();
    let (app, mut rx) = observed_app();
    let mut h = harness(app, true);
    h.run_steps(2);
    h.get_by_label("Ada Lovelace").click();
    h.run_steps(2);
    assert_eq!(h.state().selected, Some(demo::ada()));
    let cmds = drain(&mut rx);
    assert!(cmds.iter().any(|c| matches!(c, Command::OpenChat(id) if *id == demo::ada())));
}

#[test]
fn sending_puts_a_pending_message_and_asks_the_backend() {
    let (mut app, mut rx) = observed_app();
    app.open_chat(demo::ada());
    app.apply(Event::History { chat: demo::ada(), messages: demo::history(&demo::ada()) });
    app.draft_mut(&demo::ada()).push_str("  on my way  ");
    app.send_draft();

    let last = app.messages(&demo::ada()).last().unwrap();
    assert!(last.outgoing);
    assert_eq!(last.body, "on my way");
    assert_eq!(last.delivery, hush::model::Delivery::Sending);
    let ts = last.timestamp;

    let cmds = drain(&mut rx);
    assert!(cmds.iter().any(|c| matches!(c, Command::Send { text, .. } if text == "on my way")));

    app.apply(Event::SendResult { chat: demo::ada(), timestamp: ts, ok: true });
    app.apply(Event::Receipt { timestamps: vec![ts], delivery: hush::model::Delivery::Read });
    assert_eq!(app.messages(&demo::ada()).last().unwrap().delivery, hush::model::Delivery::Read);
}

#[test]
fn incoming_message_bumps_chat_and_unread() {
    let (mut app, _rx) = observed_app();
    let sam = ChatId::Contact("33333333-3333-4333-8333-333333333333".into());
    let mut m = demo::history(&demo::ada())[0].clone();
    m.chat = sam.clone();
    m.sender = "33333333-3333-4333-8333-333333333333".into();
    m.timestamp = demo::BASE + 7 * 3_600_000;
    m.body = "Are you free tonight?".into();
    app.apply(Event::Message(m));
    assert_eq!(app.chats[0].id, sam);
    assert_eq!(app.chats[0].unread, 1);
    assert_eq!(app.chats[0].preview.as_deref(), Some("Are you free tonight?"));
}

#[test]
fn only_messages_that_arrived_unread_get_read_receipts() {
    let _guard = render_lock();
    let (app, mut rx) = observed_app();
    let mut h = harness(app, true);
    // A new message arrives while another chat is open.
    let mut m = demo::history(&demo::ada())[0].clone();
    m.timestamp = demo::BASE + 7 * 3_600_000;
    m.body = "Still on for 3?".into();
    h.state_mut().apply(Event::Message(m.clone()));
    h.run_steps(2);
    assert!(drain(&mut rx).iter().all(|c| !matches!(c, Command::MarkRead { .. })), "not read yet");

    h.state_mut().open_chat(demo::ada());
    h.state_mut()
        .apply(Event::History { chat: demo::ada(), messages: demo::history(&demo::ada()) });
    h.run_steps(3);
    let reads: Vec<_> = drain(&mut rx)
        .into_iter()
        .filter_map(|c| match c {
            Command::MarkRead { messages, .. } => Some(messages),
            _ => None,
        })
        .collect();
    assert_eq!(reads, vec![vec![(m.sender.clone(), m.timestamp)]], "once, and only the new message");
}

#[test]
fn reading_on_the_phone_clears_unread() {
    let (mut app, _rx) = observed_app();
    let mut m = demo::history(&demo::ada())[0].clone();
    m.timestamp = demo::BASE + 7 * 3_600_000;
    app.apply(Event::Message(m.clone()));
    assert_eq!(app.chats[0].unread, 1);
    app.apply(Event::ReadElsewhere(vec![(m.sender.clone(), m.timestamp)]));
    assert_eq!(app.chats[0].unread, 0);
}

#[test]
fn needs_link_requests_exactly_one_code() {
    let (handle, _sink, mut rx) = backend::channel();
    let mut app = HushApp::new(handle);
    app.apply(Event::NeedsLink);
    let starts = drain(&mut rx).into_iter().filter(|c| matches!(c, Command::StartLink { .. })).count();
    assert_eq!(starts, 1);
    app.apply(Event::LinkUrl(demo::DEMO_LINK_URL.into()));
    assert!(app.showing_qr());
}

/// Reads the first QR code in an RGBA image.
fn decode_qr(img: &image::RgbaImage) -> Option<String> {
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(
        img.width() as usize,
        img.height() as usize,
        |x, y| {
            let p = img.get_pixel(x as u32, y as u32);
            ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8
        },
    );
    let grids = prepared.detect_grids();
    let (_, content) = grids.first()?.decode().ok()?;
    Some(content)
}

#[test]
fn rendered_qr_code_scans_back_to_the_link() {
    let _guard = render_lock();
    let mut h = harness(demo_app("link").unwrap(), true);
    h.run_steps(4);
    let img = h.render().expect("render");
    assert_eq!(decode_qr(&img).as_deref(), Some(demo::DEMO_LINK_URL));
}

/// The committed screenshot of a real provisioning code must still be a scannable
/// `sgnl://linkdevice` link (it is long expired, so it is safe to publish).
#[test]
fn live_link_screenshot_holds_a_signal_link() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/screens/link-live.png");
    let Ok(img) = image::open(path) else { return };
    let url = decode_qr(&img.to_rgba8()).expect("a QR code in the screenshot");
    assert!(url.starts_with("sgnl://linkdevice?uuid="), "unexpected link shape");
    assert!(url.contains("&pub_key="));
}
