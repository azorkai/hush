//! Made-up conversations for screenshots, tests and working on the UI without an
//! account. Nothing here touches the network.

use std::time::Duration;

use super::{BackendHandle, EventSink};
use crate::model::{AttachmentInfo, ChatId, ChatMessage, ChatSummary, Command, Connection, Delivery, DecodedImage, Event};

/// 2026-11-30 09:00 UTC; all demo timestamps are relative to it so screenshots are stable.
pub const BASE: u64 = 1_796_029_200_000;
const MIN: u64 = 60_000;
const HOUR: u64 = 60 * MIN;

pub const ME: &str = "00000000-0000-4000-8000-000000000000";
const ADA: &str = "11111111-1111-4111-8111-111111111111";
const LIN: &str = "22222222-2222-4222-8222-222222222222";
const SAM: &str = "33333333-3333-4333-8333-333333333333";
const NOOR: &str = "44444444-4444-4444-8444-444444444444";

pub fn ada() -> ChatId {
    ChatId::Contact(ADA.into())
}
pub fn climbing() -> ChatId {
    ChatId::Group([1; 32])
}

fn contact(id: &str) -> ChatId {
    ChatId::Contact(id.into())
}

pub fn chats() -> Vec<ChatSummary> {
    vec![
        summary(ada(), "Ada Lovelace", "You: Deal. I'll bring the notebook.", BASE + 5 * HOUR + 12 * MIN, 0),
        summary(climbing(), "Climbing crew", "Lin: Who's in for Thursday?", BASE + 4 * HOUR + 40 * MIN, 3),
        summary(contact(LIN), "Lin Chen", "Photo", BASE + 2 * HOUR, 1),
        summary(ChatId::Group([2; 32]), "Book club", "Noor: Chapter 7 was wild", BASE - 20 * HOUR, 0),
        summary(contact(SAM), "Sam Okafor", "You: Thanks, got it!", BASE - 2 * 24 * HOUR, 0),
        summary(contact(NOOR), "Noor Haddad", "See you there", BASE - 6 * 24 * HOUR, 0),
        summary(contact(ME), "Note to Self", "Passport renewal: book slot", BASE - 9 * 24 * HOUR, 0),
    ]
}

fn summary(id: ChatId, title: &str, preview: &str, at: u64, unread: u32) -> ChatSummary {
    ChatSummary {
        id,
        title: title.into(),
        preview: Some(preview.into()),
        last_activity: at,
        unread,
    }
}

fn msg(chat: &ChatId, sender: &str, name: Option<&str>, at: u64, body: &str) -> ChatMessage {
    let outgoing = sender == ME;
    ChatMessage {
        chat: chat.clone(),
        sender: sender.into(),
        sender_name: name.map(Into::into),
        timestamp: at,
        outgoing,
        body: body.into(),
        attachments: Vec::new(),
        delivery: if outgoing { Delivery::Read } else { Delivery::Sent },
    }
}

pub fn history(chat: &ChatId) -> Vec<ChatMessage> {
    let t = BASE + 4 * HOUR;
    if *chat == ada() {
        let mut v = vec![
            msg(chat, ADA, None, t, "Morning! Did you see the new engine sketches?"),
            msg(chat, ME, None, t + 3 * MIN, "Just now. The loop on page 4 is clever."),
            msg(chat, ADA, None, t + 5 * MIN, "It computes Bernoulli numbers. First program ever, probably 😄"),
            msg(chat, ADA, None, t + 6 * MIN, "Coffee at 3 to go through the rest?"),
            msg(chat, ME, None, t + 72 * MIN, "Deal. I'll bring the notebook."),
        ];
        v[4].delivery = Delivery::Delivered;
        v
    } else if *chat == climbing() {
        let mut photo = msg(chat, SAM, Some("Sam Okafor"), t + 10 * MIN, "Last week's route");
        photo.attachments.push(AttachmentInfo {
            key: "demo-photo".into(),
            content_type: "image/png".into(),
            file_name: None,
            size: 0,
            width: 480,
            height: 300,
        });
        vec![
            msg(chat, NOOR, Some("Noor Haddad"), t - 50 * MIN, "The new wall at the gym is open"),
            photo,
            msg(chat, ME, None, t + 22 * MIN, "That overhang looks brutal"),
            msg(chat, LIN, Some("Lin Chen"), t + 40 * MIN, "Who's in for Thursday?"),
        ]
    } else {
        Vec::new()
    }
}

/// A small generated picture standing in for a downloaded attachment.
pub fn photo() -> DecodedImage {
    let (w, h) = (480usize, 300usize);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let sky = y < h * 3 / 5;
            let ridge = (h as f32 * 0.45) + ((x as f32 / 37.0).sin() * 28.0) + ((x as f32 / 11.0).sin() * 9.0);
            let (r, g, b) = if sky && (y as f32) < ridge {
                (120 + (y * 60 / h) as u8, 160 + (y * 50 / h) as u8, 215)
            } else {
                let shade = ((x * 7 + y * 3) % 23) as u8;
                (88 + shade, 84 + shade, 80 + shade)
            };
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    DecodedImage { width: w, height: h, rgba: std::sync::Arc::new(rgba) }
}

pub const DEMO_LINK_URL: &str =
    "sgnl://linkdevice?uuid=demo-not-a-real-link&pub_key=BdemoDemoDemoDemoDemoDemoDemoDemoDemoDemoDemo";

/// Runs the demo backend on its own thread. `linked = false` starts at the link screen.
pub fn spawn(linked: bool) -> BackendHandle {
    let (handle, sink, mut commands) = super::channel();
    let thread = std::thread::Builder::new()
        .name("hush-demo".into())
        .spawn(move || {
            let send_ready = |sink: &EventSink| {
                sink.send(Event::Ready { own_name: Some("You".into()) });
                sink.send(Event::Chats(chats()));
                sink.send(Event::Connection(Connection::Online));
            };
            if linked {
                send_ready(&sink);
            } else {
                sink.send(Event::NeedsLink);
            }
            while let Some(command) = commands.blocking_recv() {
                match command {
                    Command::StartLink { .. } => sink.send(Event::LinkUrl(DEMO_LINK_URL.into())),
                    Command::OpenChat(chat) => sink.send(Event::History { messages: history(&chat), chat }),
                    Command::Send { chat, text, timestamp } => {
                        let mut m = msg(&chat, ME, None, timestamp, &text);
                        m.delivery = Delivery::Sending;
                        sink.send(Event::Message(m));
                        std::thread::sleep(Duration::from_millis(300));
                        sink.send(Event::SendResult { chat, timestamp, ok: true });
                        sink.send(Event::Receipt { timestamps: vec![timestamp], delivery: Delivery::Delivered });
                    }
                    Command::FetchAttachment { key } => sink.send(Event::Attachment { key, image: Ok(photo()) }),
                    Command::MarkRead { .. } => {}
                    Command::Shutdown => break,
                }
            }
        })
        .expect("spawn demo thread");
    handle.with_thread(thread)
}
