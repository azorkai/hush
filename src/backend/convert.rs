//! Pure translation from presage/libsignal content to the UI model.

use presage::libsignal_service::content::{Content, ContentBody};
use presage::libsignal_service::protocol::ServiceId;
use presage::proto::sync_message::{self, Sent};
use presage::proto::{receipt_message, AttachmentPointer, DataMessage, ReceiptMessage, SyncMessage};
use presage::store::{ContentExt, Thread};

use crate::model::{AttachmentInfo, ChatId, ChatMessage, Delivery};

/// Content type Signal uses for the overflow of a long text message.
const LONG_TEXT: &str = "text/x-signal-plain";

pub fn chat_id(thread: &Thread) -> ChatId {
    match thread {
        Thread::Contact(id) => ChatId::Contact(id.service_id_string()),
        Thread::Group(key) => ChatId::Group(*key),
    }
}

pub fn thread(chat: &ChatId) -> Option<Thread> {
    Some(match chat {
        ChatId::Contact(id) => Thread::Contact(ServiceId::parse_from_service_id_string(id)?),
        ChatId::Group(key) => Thread::Group(*key),
    })
}

/// Stable key for an attachment, derived from its (non-secret) ciphertext digest or CDN key.
pub fn attachment_key(pointer: &AttachmentPointer) -> Option<String> {
    if let Some(digest) = pointer.digest.as_deref().filter(|d| !d.is_empty()) {
        return Some(hex::encode(&digest[..digest.len().min(16)]));
    }
    use presage::proto::attachment_pointer::AttachmentIdentifier;
    match &pointer.attachment_identifier {
        Some(AttachmentIdentifier::CdnKey(k)) => Some(format!("cdn-{k}")),
        Some(AttachmentIdentifier::CdnId(id)) => Some(format!("cdnid-{id}")),
        None => None,
    }
}

pub struct Converted {
    pub message: ChatMessage,
    pub pointers: Vec<(String, AttachmentPointer)>,
}

/// The visible message carried by `content`, if any. Reactions, typing indicators,
/// receipts, group updates without text and other control messages give `None`.
pub fn message(content: &Content, own_aci: &str) -> Option<Converted> {
    let (data, outgoing) = match &content.body {
        ContentBody::DataMessage(dm) => {
            (dm, content.metadata.sender.service_id_string() == own_aci)
        }
        ContentBody::SynchronizeMessage(SyncMessage {
            content:
                Some(sync_message::Content::Sent(Sent {
                    message: Some(dm), ..
                })),
            ..
        }) => (dm, true),
        _ => return None,
    };
    if data.reaction.is_some() || data.delete.is_some() {
        return None;
    }
    let thread = Thread::try_from(content).ok()?;
    let body = data.body.clone().unwrap_or_default();

    let mut attachments = Vec::new();
    let mut pointers = Vec::new();
    for pointer in &data.attachments {
        let content_type = pointer.content_type.clone().unwrap_or_default();
        if content_type == LONG_TEXT {
            continue;
        }
        let Some(key) = attachment_key(pointer) else { continue };
        attachments.push(AttachmentInfo {
            key: key.clone(),
            content_type,
            file_name: pointer.file_name.clone(),
            size: pointer.size.unwrap_or(0) as u64,
            width: pointer.width.unwrap_or(0),
            height: pointer.height.unwrap_or(0),
        });
        pointers.push((key, pointer.clone()));
    }
    if body.trim().is_empty() && attachments.is_empty() {
        return None;
    }

    let timestamp = data.timestamp.unwrap_or_else(|| content.timestamp());
    Some(Converted {
        message: ChatMessage {
            chat: chat_id(&thread),
            sender: if outgoing {
                own_aci.to_string()
            } else {
                content.metadata.sender.service_id_string()
            },
            sender_name: None,
            timestamp,
            outgoing,
            body,
            attachments,
            delivery: Delivery::Sent,
        },
        pointers,
    })
}

/// Text for the chat list preview.
pub fn preview(message: &ChatMessage) -> String {
    let text = message.body.trim();
    let text = if text.is_empty() {
        match message.attachments.first() {
            Some(a) if a.is_image() => "Photo".to_string(),
            Some(_) => "Attachment".to_string(),
            None => String::new(),
        }
    } else {
        text.lines().next().unwrap_or("").to_string()
    };
    if message.outgoing {
        format!("You: {text}")
    } else {
        text
    }
}

/// A delivery or read receipt for our own messages.
pub fn receipt(content: &Content) -> Option<(Vec<u64>, Delivery)> {
    let ContentBody::ReceiptMessage(ReceiptMessage { r#type, timestamp }) = &content.body else {
        return None;
    };
    let kind = receipt_message::Type::try_from(r#type.unwrap_or_default()).ok()?;
    let delivery = match kind {
        receipt_message::Type::Delivery => Delivery::Delivered,
        receipt_message::Type::Read | receipt_message::Type::Viewed => Delivery::Read,
    };
    Some((timestamp.clone(), delivery))
}

/// Messages our other devices report as read (a sync message from the phone).
pub fn read_elsewhere(content: &Content) -> Option<Vec<(String, u64)>> {
    let ContentBody::SynchronizeMessage(SyncMessage { read, .. }) = &content.body else {
        return None;
    };
    let items: Vec<(String, u64)> = read
        .iter()
        .filter_map(|r| Some((r.sender_aci.clone()?, r.timestamp?)))
        .collect();
    (!items.is_empty()).then_some(items)
}

/// Applies receipts found in a thread's history to our outgoing messages.
pub fn apply_receipts(messages: &mut [ChatMessage], receipts: &[(Vec<u64>, Delivery)]) {
    for (timestamps, delivery) in receipts {
        for m in messages.iter_mut().filter(|m| m.outgoing) {
            if timestamps.contains(&m.timestamp) && *delivery > m.delivery {
                m.delivery = *delivery;
            }
        }
    }
}

pub fn text_message(text: &str, timestamp: u64) -> DataMessage {
    DataMessage {
        body: Some(text.to_string()),
        timestamp: Some(timestamp),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presage::libsignal_service::content::Metadata;
    use presage::libsignal_service::protocol::{Aci, DeviceId};

    const ALICE: &str = "6a1b4f0e-8b2e-4f63-9a4b-3e1f8d2c7a10";
    const ME: &str = "0d7f3a2c-1b4e-4c5d-8e9f-a0b1c2d3e4f5";

    fn aci(s: &str) -> ServiceId {
        Aci::from_uuid_bytes(*uuid_bytes(s)).into()
    }

    fn uuid_bytes(s: &str) -> Box<[u8; 16]> {
        let hex: String = s.chars().filter(|c| *c != '-').collect();
        let v = hex::decode(hex).unwrap();
        Box::new(v.try_into().unwrap())
    }

    fn content(sender: &str, destination: &str, body: ContentBody, ts: u64) -> Content {
        use chrono::TimeZone;
        Content {
            metadata: Metadata {
                sender: aci(sender),
                sender_device: DeviceId::try_from(1u32).unwrap(),
                destination: aci(destination),
                server_guid: None,
                client_timestamp: chrono::Utc.timestamp_millis_opt(ts as i64).unwrap(),
                server_timestamp: chrono::Utc.timestamp_millis_opt(ts as i64).unwrap(),
                needs_receipt: false,
                unidentified_sender: false,
                was_plaintext: false,
                pni_verified: None,
            },
            body,
        }
    }

    #[test]
    fn incoming_text() {
        let c = content(ALICE, ME, text_message("hi there", 1000).into(), 1000);
        let m = message(&c, ME).unwrap().message;
        assert!(!m.outgoing);
        assert_eq!(m.body, "hi there");
        assert_eq!(m.timestamp, 1000);
        assert_eq!(m.chat, ChatId::Contact(ALICE.to_string()));
    }

    #[test]
    fn synced_sent_message_is_outgoing() {
        let sent = Sent {
            destination_service_id: Some(ALICE.to_string()),
            timestamp: Some(2000),
            message: Some(text_message("from my phone", 2000)),
            ..Default::default()
        };
        let sync = SyncMessage {
            content: Some(sync_message::Content::Sent(sent)),
            ..Default::default()
        };
        let c = content(ME, ME, sync.into(), 2000);
        let m = message(&c, ME).unwrap().message;
        assert!(m.outgoing);
        assert_eq!(m.chat, ChatId::Contact(ALICE.to_string()));
        assert_eq!(preview(&m), "You: from my phone");
    }

    #[test]
    fn reactions_and_empty_messages_are_hidden() {
        let mut dm = text_message("", 3000);
        assert!(message(&content(ALICE, ME, dm.clone().into(), 3000), ME).is_none());
        dm.body = Some("x".into());
        dm.reaction = Some(Default::default());
        assert!(message(&content(ALICE, ME, dm.into(), 3000), ME).is_none());
    }

    #[test]
    fn image_attachment_is_listed_and_long_text_skipped() {
        let mut dm = text_message("", 4000);
        dm.attachments = vec![
            AttachmentPointer {
                content_type: Some("image/jpeg".into()),
                digest: Some(vec![0xab; 32]),
                width: Some(640),
                height: Some(480),
                ..Default::default()
            },
            AttachmentPointer {
                content_type: Some(LONG_TEXT.into()),
                digest: Some(vec![0xcd; 32]),
                ..Default::default()
            },
        ];
        let conv = message(&content(ALICE, ME, dm.into(), 4000), ME).unwrap();
        assert_eq!(conv.message.attachments.len(), 1);
        assert_eq!(conv.pointers.len(), 1);
        assert!(conv.message.attachments[0].is_image());
        assert_eq!(preview(&conv.message), "Photo");
    }

    #[test]
    fn receipts_upgrade_delivery_but_never_downgrade() {
        let read = ReceiptMessage {
            r#type: Some(receipt_message::Type::Read.into()),
            timestamp: vec![10],
        };
        let r = receipt(&content(ALICE, ME, read.into(), 20)).unwrap();
        assert_eq!(r, (vec![10], Delivery::Read));

        let mut msgs = vec![ChatMessage {
            chat: ChatId::Contact(ALICE.into()),
            sender: ME.into(),
            sender_name: None,
            timestamp: 10,
            outgoing: true,
            body: "x".into(),
            attachments: vec![],
            delivery: Delivery::Sent,
        }];
        apply_receipts(&mut msgs, &[r, (vec![10], Delivery::Delivered)]);
        assert_eq!(msgs[0].delivery, Delivery::Read);
    }

    #[test]
    fn read_sync_from_phone() {
        let sync = SyncMessage {
            read: vec![sync_message::Read {
                sender_aci: Some(ALICE.into()),
                timestamp: Some(1000),
                sender_aci_binary: None,
            }],
            ..Default::default()
        };
        let c = content(ME, ME, sync.into(), 5000);
        assert_eq!(read_elsewhere(&c), Some(vec![(ALICE.to_string(), 1000)]));
        assert!(message(&c, ME).is_none());
    }

    #[test]
    fn chat_id_round_trips_through_thread() {
        let id = ChatId::Contact(ALICE.to_string());
        assert_eq!(chat_id(&thread(&id).unwrap()), id);
        let g = ChatId::Group([3; 32]);
        assert_eq!(chat_id(&thread(&g).unwrap()), g);
        assert!(thread(&ChatId::Contact("not-a-uuid".into())).is_none());
    }
}
