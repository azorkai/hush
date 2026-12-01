//! The egui front end. `HushApp::show` draws everything into a given `Ui`, so the
//! same code runs in the native window and in offscreen snapshot rendering.

mod chats;
mod conversation;
mod link;
pub mod theme;
pub mod time;

use std::collections::HashMap;

use crate::backend::BackendHandle;
use crate::model::{ChatId, ChatMessage, ChatSummary, Command, Connection, DecodedImage, Delivery, Event};
use crate::platform::{NotificationContent, Notifier, Silent};

pub use link::LinkState;
use time::Clock;

pub enum Screen {
    /// Waiting for the backend to report whether an account exists.
    Starting,
    Link(LinkState),
    Main,
    Fatal(String),
}

pub(crate) enum ImageSlot {
    Loading,
    Decoded(DecodedImage),
    Ready(egui::TextureHandle),
    Failed(String),
}

pub struct HushApp {
    backend: BackendHandle,
    pub screen: Screen,
    pub connection: Connection,
    pub chats: Vec<ChatSummary>,
    pub selected: Option<ChatId>,
    histories: HashMap<ChatId, Vec<ChatMessage>>,
    drafts: HashMap<ChatId, String>,
    search: String,
    images: HashMap<String, ImageSlot>,
    /// Incoming messages that arrived unread, per chat: (sender, sent timestamp).
    /// Only these get read receipts, never old history.
    unread: HashMap<ChatId, Vec<(String, u64)>>,
    notifier: Box<dyn Notifier>,
    pub notification_content: NotificationContent,
    pub clock: Clock,
    pub device_name: String,
    own_name: Option<String>,
    status_line: Option<String>,
    /// The window has focus; assumed true where there is no window (snapshots).
    focused: bool,
    /// Scroll the open conversation to the bottom on the next frame.
    scroll_to_bottom: bool,
}

impl HushApp {
    pub fn new(backend: BackendHandle) -> Self {
        HushApp {
            backend,
            screen: Screen::Starting,
            connection: Connection::Offline,
            chats: Vec::new(),
            selected: None,
            histories: HashMap::new(),
            drafts: HashMap::new(),
            search: String::new(),
            images: HashMap::new(),
            unread: HashMap::new(),
            notifier: Box::new(Silent),
            notification_content: NotificationContent::NameAndMessage,
            clock: Clock::local(),
            device_name: default_device_name(),
            own_name: None,
            status_line: None,
            focused: true,
            scroll_to_bottom: false,
        }
    }

    pub fn with_notifier(mut self, notifier: Box<dyn Notifier>) -> Self {
        self.notifier = notifier;
        self
    }

    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    pub fn backend(&self) -> &BackendHandle {
        &self.backend
    }

    /// The QR is on screen and waiting for the phone.
    pub fn showing_qr(&self) -> bool {
        matches!(&self.screen, Screen::Link(LinkState::Showing { .. }))
    }

    pub fn messages(&self, chat: &ChatId) -> &[ChatMessage] {
        self.histories.get(chat).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn draft_mut(&mut self, chat: &ChatId) -> &mut String {
        self.drafts.entry(chat.clone()).or_default()
    }

    pub fn open_chat(&mut self, chat: ChatId) {
        if let Some(s) = self.chats.iter_mut().find(|c| c.id == chat) {
            s.unread = 0;
        }
        self.backend.send(Command::OpenChat(chat.clone()));
        self.selected = Some(chat);
        self.scroll_to_bottom = true;
    }

    pub fn send_draft(&mut self) {
        let Some(chat) = self.selected.clone() else { return };
        let text = self.drafts.get(&chat).map(|d| d.trim().to_string()).unwrap_or_default();
        if text.is_empty() {
            return;
        }
        self.drafts.remove(&chat);
        let timestamp = crate::model::now_millis();
        let pending = ChatMessage {
            chat: chat.clone(),
            sender: String::new(),
            sender_name: None,
            timestamp,
            outgoing: true,
            body: text.clone(),
            attachments: Vec::new(),
            delivery: Delivery::Sending,
        };
        self.insert_message(pending);
        self.backend.send(Command::Send { chat, text, timestamp });
        self.scroll_to_bottom = true;
    }

    /// Applies one backend event to the UI state.
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::NeedsLink => {
                self.screen = Screen::Link(LinkState::Requesting);
                self.backend.send(Command::StartLink { device_name: self.device_name.clone() });
            }
            Event::LinkUrl(url) => self.screen = Screen::Link(LinkState::showing(url)),
            Event::LinkFailed(reason) => self.screen = Screen::Link(LinkState::Failed(reason)),
            Event::Linked => self.screen = Screen::Link(LinkState::Syncing),
            Event::Ready { own_name } => {
                self.own_name = own_name;
                self.screen = Screen::Main;
            }
            Event::Connection(c) => self.connection = c,
            Event::Chats(mut chats) => {
                for chat in &mut chats {
                    if let Some(old) = self.chats.iter().find(|o| o.id == chat.id) {
                        chat.unread = chat.unread.max(old.unread);
                        if old.last_activity > chat.last_activity {
                            chat.last_activity = old.last_activity;
                            chat.preview = old.preview.clone();
                        }
                    }
                }
                self.chats = chats;
                self.sort_chats();
            }
            Event::History { chat, messages } => {
                // Keep messages that arrived live but are not in the stored page yet.
                let mut merged = messages;
                if let Some(old) = self.histories.get(&chat) {
                    for m in old {
                        if !merged.iter().any(|n| same_message(n, m)) {
                            merged.push(m.clone());
                        }
                    }
                    merged.sort_by_key(|m| m.timestamp);
                }
                self.histories.insert(chat.clone(), merged);
                if self.selected.as_ref() == Some(&chat) {
                    self.scroll_to_bottom = true;
                }
            }
            Event::Message(message) => self.on_message(message),
            Event::Receipt { timestamps, delivery } => {
                for messages in self.histories.values_mut() {
                    for m in messages.iter_mut().filter(|m| m.outgoing && timestamps.contains(&m.timestamp)) {
                        if delivery > m.delivery || m.delivery == Delivery::Sending {
                            m.delivery = delivery;
                        }
                    }
                }
            }
            Event::SendResult { chat, timestamp, ok } => {
                if let Some(m) = self
                    .histories
                    .get_mut(&chat)
                    .and_then(|h| h.iter_mut().find(|m| m.outgoing && m.timestamp == timestamp))
                {
                    if !ok {
                        m.delivery = Delivery::Failed;
                    } else if m.delivery == Delivery::Sending {
                        m.delivery = Delivery::Sent;
                    }
                }
            }
            Event::Attachment { key, image } => {
                let slot = match image {
                    Ok(img) => ImageSlot::Decoded(img),
                    Err(e) => ImageSlot::Failed(e),
                };
                self.images.insert(key, slot);
            }
            Event::ReadElsewhere(read) => {
                for (chat, pending) in self.unread.iter_mut() {
                    let before = pending.len();
                    pending.retain(|k| !read.contains(k));
                    let cleared = (before - pending.len()) as u32;
                    if let Some(s) = self.chats.iter_mut().find(|c| c.id == *chat) {
                        s.unread = s.unread.saturating_sub(cleared);
                    }
                }
            }
            Event::Fatal(reason) => self.screen = Screen::Fatal(reason),
            Event::Error(e) => self.status_line = Some(e),
        }
    }

    fn on_message(&mut self, message: ChatMessage) {
        let viewing = self.selected.as_ref() == Some(&message.chat) && self.focused;
        let preview = crate::backend::convert::preview(&message);
        match self.chats.iter_mut().find(|c| c.id == message.chat) {
            Some(summary) => {
                if message.timestamp >= summary.last_activity {
                    summary.last_activity = message.timestamp;
                    summary.preview = Some(preview.clone());
                }
                if !message.outgoing && !viewing {
                    summary.unread += 1;
                }
            }
            None => self.chats.push(ChatSummary {
                id: message.chat.clone(),
                title: message.sender_name.clone().unwrap_or_else(|| "New conversation".into()),
                preview: Some(preview.clone()),
                last_activity: message.timestamp,
                unread: u32::from(!message.outgoing && !viewing),
            }),
        }
        self.sort_chats();

        // Only notify once caught up, so a backlog after being offline does not flood the desktop.
        if !message.outgoing && !viewing && self.connection == Connection::Online {
            let chat_title = self
                .chats
                .iter()
                .find(|c| c.id == message.chat)
                .map(|c| c.title.clone())
                .unwrap_or_default();
            let title = match (&message.sender_name, message.chat.is_group()) {
                (Some(name), true) => format!("{name} in {chat_title}"),
                _ => chat_title,
            };
            match self.notification_content {
                NotificationContent::NameAndMessage => self.notifier.notify(&title, &preview),
                NotificationContent::NameOnly => self.notifier.notify(&title, "New message"),
                NotificationContent::Off => {}
            }
        }
        if self.selected.as_ref() == Some(&message.chat) {
            self.scroll_to_bottom = true;
        }
        if !message.outgoing && !message.sender.is_empty() {
            self.unread
                .entry(message.chat.clone())
                .or_default()
                .push((message.sender.clone(), message.timestamp));
        }
        self.insert_message(message);
    }

    fn insert_message(&mut self, message: ChatMessage) {
        let history = self.histories.entry(message.chat.clone()).or_default();
        if let Some(existing) = history.iter_mut().find(|m| same_message(m, &message)) {
            let delivery = existing.delivery.max(message.delivery);
            *existing = message;
            existing.delivery = delivery;
        } else {
            let at = history.partition_point(|m| m.timestamp <= message.timestamp);
            history.insert(at, message);
        }
    }

    fn sort_chats(&mut self) {
        self.chats
            .sort_by(|a, b| b.last_activity.cmp(&a.last_activity).then_with(|| a.title.cmp(&b.title)));
    }

    /// Reports the open chat's unread messages as read, once each.
    fn report_read(&mut self) {
        if !self.focused || self.connection == Connection::Offline {
            return;
        }
        let Some(chat) = self.selected.clone() else { return };
        let Some(unread) = self.unread.remove(&chat).filter(|u| !u.is_empty()) else { return };
        if let Some(s) = self.chats.iter_mut().find(|c| c.id == chat) {
            s.unread = 0;
        }
        self.backend.send(Command::MarkRead { chat, messages: unread });
    }

    pub(crate) fn image(&mut self, ctx: &egui::Context, key: &str) -> Option<&ImageSlot> {
        let slot = match self.images.remove(key) {
            None => {
                self.backend.send(Command::FetchAttachment { key: key.to_string() });
                ImageSlot::Loading
            }
            Some(ImageSlot::Decoded(img)) => {
                let color = egui::ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                ImageSlot::Ready(ctx.load_texture(format!("att-{key}"), color, egui::TextureOptions::LINEAR))
            }
            Some(other) => other,
        };
        self.images.insert(key.to_string(), slot);
        self.images.get(key)
    }

    fn drain_events(&mut self) {
        while let Some(event) = self.backend.try_recv() {
            self.apply(event);
        }
    }

    /// Draws the whole app.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.drain_events();
        self.focused = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));

        match &self.screen {
            Screen::Starting => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.centered_and_justified(|ui| ui.spinner());
                });
            }
            Screen::Fatal(reason) => {
                let reason = reason.clone();
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() * 0.3);
                        ui.heading("hush cannot start");
                        ui.add_space(8.0);
                        ui.label(reason);
                    });
                });
            }
            Screen::Link(_) => link::show(self, ui),
            Screen::Main => {
                self.report_read();
                chats::show(self, ui);
                conversation::show(self, ui);
            }
        }
    }

    fn connection_label(&self) -> Option<&'static str> {
        match self.connection {
            Connection::Online => None,
            Connection::Syncing => Some("Syncing messages..."),
            Connection::Connecting => Some("Connecting..."),
            Connection::Offline => Some("Offline"),
        }
    }
}

fn same_message(a: &ChatMessage, b: &ChatMessage) -> bool {
    a.timestamp == b.timestamp && a.outgoing == b.outgoing && (a.outgoing || a.sender == b.sender)
}

fn default_device_name() -> String {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    if host.trim().is_empty() {
        "hush".into()
    } else {
        format!("hush on {}", host.trim())
    }
}

impl eframe::App for HushApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
