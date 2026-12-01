//! Types shared between the UI and the backends.
//!
//! The UI never sees presage or libsignal types. A backend (the real Signal one,
//! or the demo one used for screenshots and tests) translates into these.

use std::fmt;
use std::sync::Arc;

/// Identifies a conversation.
///
/// `Contact` holds a service id string (`<uuid>` or `PNI:<uuid>`).
/// `Group` holds the group master key; it is a secret, so `Debug` never prints it.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChatId {
    Contact(String),
    Group([u8; 32]),
}

impl fmt::Debug for ChatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChatId::Contact(id) => write!(f, "Contact({id})"),
            ChatId::Group(_) => write!(f, "Group(<redacted>)"),
        }
    }
}

impl ChatId {
    pub fn is_group(&self) -> bool {
        matches!(self, ChatId::Group(_))
    }

    /// Stable, non-secret key for egui ids and caches.
    pub fn ui_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChatSummary {
    pub id: ChatId,
    pub title: String,
    /// Plain-text preview of the newest message.
    pub preview: Option<String>,
    /// Milliseconds since the Unix epoch of the newest message, 0 if none.
    pub last_activity: u64,
    pub unread: u32,
}

impl ChatSummary {
    pub fn initials(&self) -> String {
        initials(&self.title)
    }
}

pub fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(c) = word.chars().find(|c| c.is_alphanumeric()) {
            out.extend(c.to_uppercase());
        }
    }
    if out.is_empty() {
        out.push('#');
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Delivery {
    Sending,
    Sent,
    Delivered,
    Read,
    Failed,
}

/// A message as the UI shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatMessage {
    pub chat: ChatId,
    /// Sender's service id string. For our own messages, our ACI.
    pub sender: String,
    pub sender_name: Option<String>,
    /// Sent timestamp in ms, which Signal uses as the message id together with the sender.
    pub timestamp: u64,
    pub outgoing: bool,
    pub body: String,
    pub attachments: Vec<AttachmentInfo>,
    /// Only meaningful for outgoing messages.
    pub delivery: Delivery,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttachmentInfo {
    /// Opaque key the backend uses to find the attachment again.
    pub key: String,
    pub content_type: String,
    pub file_name: Option<String>,
    pub size: u64,
    pub width: u32,
    pub height: u32,
}

impl AttachmentInfo {
    pub fn is_image(&self) -> bool {
        self.content_type.starts_with("image/")
    }
}

/// Decoded, size-limited RGBA image ready for a texture.
#[derive(Clone)]
pub struct DecodedImage {
    pub width: usize,
    pub height: usize,
    pub rgba: Arc<Vec<u8>>,
}

impl fmt::Debug for DecodedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DecodedImage({}x{})", self.width, self.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Offline,
    Connecting,
    /// Connected and draining the server-side queue.
    Syncing,
    Online,
}

/// From the backend to the UI.
#[derive(Debug)]
pub enum Event {
    /// No account on this machine: the UI shows the "link this device" screen.
    NeedsLink,
    /// A provisioning URL (`sgnl://linkdevice?...`) to show as a QR code.
    LinkUrl(String),
    LinkFailed(String),
    /// Linking finished; contacts and groups are being synchronised.
    Linked,
    Ready {
        own_name: Option<String>,
    },
    Connection(Connection),
    Chats(Vec<ChatSummary>),
    History {
        chat: ChatId,
        messages: Vec<ChatMessage>,
    },
    /// A new incoming or outgoing (sent from another device, or by us) message.
    Message(ChatMessage),
    /// Delivery state of our own messages changed.
    Receipt {
        timestamps: Vec<u64>,
        delivery: Delivery,
    },
    SendResult {
        chat: ChatId,
        timestamp: u64,
        ok: bool,
    },
    /// Messages read on another of our devices (e.g. the phone): (sender, sent timestamp).
    ReadElsewhere(Vec<(String, u64)>),
    Attachment {
        key: String,
        image: Result<DecodedImage, String>,
    },
    /// A fatal problem the user must act on (e.g. the database key is missing).
    Fatal(String),
    Error(String),
}

/// From the UI to the backend.
#[derive(Debug, Clone)]
pub enum Command {
    StartLink { device_name: String },
    OpenChat(ChatId),
    Send { chat: ChatId, text: String, timestamp: u64 },
    /// The user has seen these incoming messages: (sender, sent timestamp).
    MarkRead { chat: ChatId, messages: Vec<(String, u64)> },
    FetchAttachment { key: String },
    Shutdown,
}

pub fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_from_names() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("ümit"), "Ü");
        assert_eq!(initials("  "), "#");
        assert_eq!(initials("Book club 2026"), "BC");
    }

    #[test]
    fn group_id_is_redacted_in_debug() {
        let id = ChatId::Group([7u8; 32]);
        assert_eq!(format!("{id:?}"), "Group(<redacted>)");
    }
}
