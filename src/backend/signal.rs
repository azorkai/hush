//! The real backend: presage (on libsignal) as a linked secondary device.
//!
//! presage's futures are not `Send`, so everything runs on one dedicated thread with a
//! current-thread tokio runtime and a `LocalSet`, the same way `presage-cli` does it.
//!
//! Nothing here logs message contents, keys, provisioning URLs or group master keys.

use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::Duration;

use futures::channel::oneshot;
use futures::{future, StreamExt};
use presage::libsignal_service::configuration::SignalServers;
use presage::libsignal_service::protocol::{Aci, ServiceId};
use presage::manager::Registered;
use presage::model::identity::OnNewIdentity;
use presage::model::messages::Received;
use presage::proto::{receipt_message, sync_message, AttachmentPointer, ReceiptMessage, SyncMessage};
use presage::store::{ContentsStore, MessagesQueryParams, StateStore, Thread};
use presage::Manager;
use presage_store_sqlite::SqliteStore;
use sqlx::sqlite::SqliteConnectOptions;
use tokio::sync::mpsc::UnboundedReceiver;
use tracing::{info, warn};

use super::{convert, BackendHandle, EventSink};
use crate::media;
use crate::model::{ChatId, ChatMessage, ChatSummary, Command, Connection, Event};
use crate::secrets::DbKey;

type Linked = Manager<SqliteStore, Registered>;

pub enum Database {
    /// Throw-away database, for the snapshot mode and tests.
    Memory,
    File { path: PathBuf, key: DbKey },
}

pub struct Config {
    pub database: Database,
}

/// Messages loaded when a chat is opened.
const HISTORY_LIMIT: u64 = 300;
const MAX_BACKOFF: Duration = Duration::from_secs(300);

pub fn spawn(config: Config) -> BackendHandle {
    let (handle, sink, commands) = super::channel();
    let thread = std::thread::Builder::new()
        .name("hush-signal".into())
        // libsignal's post-quantum code uses large stack frames.
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => {
                    sink.send(Event::Fatal(format!("Could not start the network runtime: {e}")));
                    return;
                }
            };
            let local = tokio::task::LocalSet::new();
            local.block_on(&runtime, run(config, sink, commands));
        })
        .expect("spawn backend thread");
    handle.with_thread(thread)
}

async fn open_store(database: &Database) -> Result<SqliteStore, String> {
    match database {
        // A shared-cache URI so all pooled connections see the same in-memory database.
        Database::Memory => {
            SqliteStore::open("sqlite:file:hush-memory?mode=memory&cache=shared", OnNewIdentity::Trust)
                .await
        }
        Database::File { path, key } => {
            let options = SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true)
                .foreign_keys(true)
                .pragma("key", key.pragma_value());
            SqliteStore::open_with_options(options, OnNewIdentity::Trust).await
        }
    }
    .map_err(|e| e.to_string())
}

async fn run(config: Config, sink: EventSink, mut commands: UnboundedReceiver<Command>) {
    sink.send(Event::Connection(Connection::Offline));
    let store = match open_store(&config.database).await {
        Ok(s) => s,
        Err(e) => {
            sink.send(Event::Fatal(format!("Could not open the local database: {e}")));
            return;
        }
    };

    let manager = if store.is_registered().await {
        match Box::pin(Manager::load_registered(store)).await {
            Ok(m) => m,
            Err(e) => {
                sink.send(Event::Fatal(format!("Could not load the linked account: {e}")));
                return;
            }
        }
    } else {
        sink.send(Event::NeedsLink);
        match wait_for_link(store, &sink, &mut commands).await {
            Some(m) => m,
            None => return,
        }
    };

    Session::new(manager, sink).run(commands).await;
}

/// Links only when the user asks for it, once per request. Never retries by itself.
async fn wait_for_link(
    store: SqliteStore,
    sink: &EventSink,
    commands: &mut UnboundedReceiver<Command>,
) -> Option<Linked> {
    loop {
        let device_name = match commands.recv().await {
            Some(Command::StartLink { device_name }) => device_name,
            Some(Command::Shutdown) | None => return None,
            Some(_) => continue,
        };
        let (tx, rx) = oneshot::channel();
        let link = Box::pin(Manager::link_secondary_device(
            store.clone(),
            SignalServers::Production,
            device_name,
            tx,
        ));
        let show = {
            let sink = sink.clone();
            async move {
                if let Ok(url) = rx.await {
                    info!("provisioning link received, waiting for the phone");
                    sink.send(Event::LinkUrl(url.to_string()));
                }
            }
        };
        let linking = future::join(link, show);
        tokio::pin!(linking);
        let result = loop {
            tokio::select! {
                (result, ()) = &mut linking => break result,
                command = commands.recv() => match command {
                    Some(Command::Shutdown) | None => return None,
                    // A second request while one is running is ignored.
                    Some(_) => {}
                },
            }
        };
        match result {
            Ok(manager) => {
                info!("device linked");
                sink.send(Event::Linked);
                return Some(manager);
            }
            Err(e) => {
                warn!(error = %e, "linking failed");
                sink.send(Event::LinkFailed(e.to_string()));
            }
        }
    }
}

struct Session {
    manager: Linked,
    sink: EventSink,
    own_aci: String,
    names: HashMap<String, String>,
    pointers: HashMap<String, AttachmentPointer>,
    known_chats: HashSet<ChatId>,
    /// The server queue has been drained since the last (re)connect.
    synced: bool,
    queued: Vec<Command>,
    read_receipts: bool,
}

impl Session {
    fn new(manager: Linked, sink: EventSink) -> Self {
        let own_aci = ServiceId::from(manager.registration_data().service_ids.aci()).service_id_string();
        Session {
            manager,
            sink,
            own_aci,
            names: HashMap::new(),
            pointers: HashMap::new(),
            known_chats: HashSet::new(),
            synced: false,
            queued: Vec::new(),
            read_receipts: true,
        }
    }

    async fn run(mut self, mut commands: UnboundedReceiver<Command>) {
        self.load_settings().await;
        self.send_chats().await;
        self.sink.send(Event::Ready { own_name: self.names.get(&self.own_aci).cloned() });

        let mut backoff = Duration::from_secs(2);
        loop {
            self.sink.send(Event::Connection(Connection::Connecting));
            let mut receiver = self.manager.clone();
            match Box::pin(receiver.receive_messages()).await {
                Ok(stream) => {
                    self.sink.send(Event::Connection(Connection::Syncing));
                    futures::pin_mut!(stream);
                    loop {
                        tokio::select! {
                            item = stream.next() => match item {
                                Some(received) => {
                                    backoff = Duration::from_secs(2);
                                    self.on_received(received).await;
                                }
                                None => break,
                            },
                            command = commands.recv() => match command {
                                Some(Command::Shutdown) | None => return,
                                Some(command) => self.on_command(command).await,
                            },
                        }
                    }
                    info!("message stream closed");
                }
                Err(e) => warn!(error = %e, "could not connect"),
            }
            self.synced = false;
            self.sink.send(Event::Connection(Connection::Offline));
            if self.idle(backoff, &mut commands).await.is_break() {
                return;
            }
            backoff = (backoff * 2).min(MAX_BACKOFF);
        }
    }

    /// Waits before reconnecting, still answering commands that only need the local store.
    async fn idle(&mut self, duration: Duration, commands: &mut UnboundedReceiver<Command>) -> ControlFlow<()> {
        let sleep = tokio::time::sleep(duration);
        tokio::pin!(sleep);
        loop {
            tokio::select! {
                () = &mut sleep => return ControlFlow::Continue(()),
                command = commands.recv() => match command {
                    Some(Command::Shutdown) | None => return ControlFlow::Break(()),
                    Some(command) => self.on_command(command).await,
                },
            }
        }
    }

    async fn load_settings(&mut self) {
        if let Ok(Some(settings)) = self.manager.store().load_settings().await {
            self.read_receipts = settings.read_receipts;
        }
    }

    async fn on_received(&mut self, received: Received) {
        match received {
            Received::QueueEmpty => {
                self.synced = true;
                self.load_settings().await;
                self.sink.send(Event::Connection(Connection::Online));
                self.send_chats().await;
                for command in std::mem::take(&mut self.queued) {
                    self.on_command(command).await;
                }
            }
            Received::DecryptionError(_) => warn!("a message could not be decrypted"),
            Received::Content(content) => {
                if content.metadata.sender.service_id_string() != self.own_aci {
                    if let Some((timestamps, delivery)) = convert::receipt(&content) {
                        self.sink.send(Event::Receipt { timestamps, delivery });
                        return;
                    }
                }
                if let Some(read) = convert::read_elsewhere(&content) {
                    self.sink.send(Event::ReadElsewhere(read));
                }
                if let Some(converted) = convert::message(&content, &self.own_aci) {
                    self.pointers.extend(converted.pointers);
                    let mut message = converted.message;
                    self.fill_name(&mut message);
                    let new_chat = self.known_chats.insert(message.chat.clone());
                    self.sink.send(Event::Message(message));
                    if new_chat && self.synced {
                        self.send_chats().await;
                    }
                }
            }
        }
    }

    async fn on_command(&mut self, command: Command) {
        match command {
            Command::OpenChat(chat) => self.history(chat).await,
            Command::Send { .. } | Command::MarkRead { .. } if !self.synced => self.queued.push(command),
            Command::Send { chat, text, timestamp } => self.send_text(chat, text, timestamp).await,
            Command::MarkRead { chat: _, messages } => self.mark_read(messages).await,
            Command::FetchAttachment { key } => self.fetch_attachment(key),
            Command::StartLink { .. } | Command::Shutdown => {}
        }
    }

    fn fill_name(&self, message: &mut ChatMessage) {
        if !message.outgoing {
            message.sender_name = self.names.get(&message.sender).cloned();
        }
    }

    async fn send_chats(&mut self) {
        let store = self.manager.store().clone();
        let mut threads: Vec<(Thread, String)> = Vec::new();
        self.names.clear();
        match store.contacts().await {
            Ok(contacts) => {
                for contact in contacts.flatten() {
                    let id: ServiceId = Aci::from_uuid_bytes(contact.uuid.into_bytes()).into();
                    let key = id.service_id_string();
                    let title = if key == self.own_aci {
                        "Note to Self".to_string()
                    } else if !contact.name.trim().is_empty() {
                        contact.name.clone()
                    } else if let Some(phone) = &contact.phone_number {
                        phone.to_string()
                    } else {
                        continue;
                    };
                    self.names.insert(key, title.clone());
                    threads.push((Thread::Contact(id), title));
                }
            }
            Err(e) => warn!(error = %e, "could not read contacts"),
        }
        match store.groups().await {
            Ok(groups) => {
                for (key, group) in groups.flatten() {
                    let title = if group.title.trim().is_empty() {
                        "Unnamed group".to_string()
                    } else {
                        group.title
                    };
                    threads.push((Thread::Group(key), title));
                }
            }
            Err(e) => warn!(error = %e, "could not read groups"),
        }

        let mut chats = Vec::with_capacity(threads.len());
        for (thread, title) in threads {
            let mut summary = ChatSummary {
                id: convert::chat_id(&thread),
                title,
                preview: None,
                last_activity: 0,
                unread: 0,
            };
            if let Ok(messages) = store
                .messages(&thread, MessagesQueryParams::from(..).limit(25))
                .await
            {
                if let Some(m) = messages
                    .flatten()
                    .find_map(|c| convert::message(&c, &self.own_aci))
                {
                    summary.preview = Some(convert::preview(&m.message));
                    summary.last_activity = m.message.timestamp;
                }
            }
            self.known_chats.insert(summary.id.clone());
            chats.push(summary);
        }
        chats.sort_by(|a, b| b.last_activity.cmp(&a.last_activity).then_with(|| a.title.cmp(&b.title)));
        self.sink.send(Event::Chats(chats));
    }

    async fn history(&mut self, chat: ChatId) {
        let Some(thread) = convert::thread(&chat) else { return };
        let iter = match self
            .manager
            .store()
            .messages(&thread, MessagesQueryParams::from(..).limit(HISTORY_LIMIT))
            .await
        {
            Ok(iter) => iter,
            Err(e) => {
                warn!(error = %e, "could not read history");
                return;
            }
        };
        let mut messages = Vec::new();
        let mut receipts = Vec::new();
        for content in iter.flatten() {
            let from_us = content.metadata.sender.service_id_string() == self.own_aci;
            if let Some(r) = convert::receipt(&content).filter(|_| !from_us) {
                receipts.push(r);
            } else if let Some(converted) = convert::message(&content, &self.own_aci) {
                self.pointers.extend(converted.pointers);
                let mut m = converted.message;
                self.fill_name(&mut m);
                messages.push(m);
            }
        }
        messages.reverse();
        convert::apply_receipts(&mut messages, &receipts);
        self.sink.send(Event::History { chat, messages });
    }

    async fn send_text(&mut self, chat: ChatId, text: String, timestamp: u64) {
        let message = convert::text_message(&text, timestamp);
        let result = match convert::thread(&chat) {
            Some(Thread::Contact(id)) => Box::pin(self.manager.send_message(id, message, timestamp))
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
            Some(Thread::Group(key)) => {
                Box::pin(self.manager.send_message_to_group(&key, message, timestamp))
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
            None => Err("unknown chat".to_string()),
        };
        if let Err(e) = &result {
            warn!(error = %e, "send failed");
        }
        self.sink.send(Event::SendResult { chat, timestamp, ok: result.is_ok() });
    }

    /// Sends read receipts to the senders (if the account allows it) and tells our
    /// other devices, so the phone clears its unread badge too.
    async fn mark_read(&mut self, messages: Vec<(String, u64)>) {
        if messages.is_empty() {
            return;
        }
        let now = crate::model::now_millis();
        if self.read_receipts {
            let mut by_sender: HashMap<String, Vec<u64>> = HashMap::new();
            for (sender, ts) in &messages {
                by_sender.entry(sender.clone()).or_default().push(*ts);
            }
            for (sender, timestamps) in by_sender {
                let Some(id) = ServiceId::parse_from_service_id_string(&sender) else { continue };
                let receipt = ReceiptMessage {
                    r#type: Some(receipt_message::Type::Read.into()),
                    timestamp: timestamps,
                };
                if let Err(e) = Box::pin(self.manager.send_message(id, receipt, now)).await {
                    warn!(error = %e, "could not send read receipt");
                }
            }
        }
        let sync = SyncMessage {
            read: messages
                .into_iter()
                .map(|(sender, timestamp)| sync_message::Read {
                    sender_aci: Some(sender),
                    timestamp: Some(timestamp),
                    sender_aci_binary: None,
                })
                .collect(),
            ..SyncMessage::with_padding(&mut rand::rng())
        };
        if let Some(own) = ServiceId::parse_from_service_id_string(&self.own_aci) {
            if let Err(e) = Box::pin(self.manager.send_message(own, sync, now)).await {
                warn!(error = %e, "could not sync read state to other devices");
            }
        }
    }

    /// Downloads in the background so the message stream keeps flowing.
    fn fetch_attachment(&self, key: String) {
        let Some(pointer) = self.pointers.get(&key).cloned() else {
            self.sink.send(Event::Attachment { key, image: Err("unknown attachment".into()) });
            return;
        };
        if pointer.size.unwrap_or(0) as usize > media::MAX_INPUT_BYTES {
            self.sink.send(Event::Attachment { key, image: Err("attachment too large".into()) });
            return;
        }
        let manager = self.manager.clone();
        let sink = self.sink.clone();
        tokio::task::spawn_local(async move {
            let image = match manager.get_attachment(&pointer).await {
                Ok(bytes) => tokio::task::spawn_blocking(move || media::decode(&bytes))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string())),
                Err(e) => Err(e.to_string()),
            };
            sink.send(Event::Attachment { key, image });
        });
    }
}
