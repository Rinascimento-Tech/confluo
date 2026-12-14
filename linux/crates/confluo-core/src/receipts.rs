use std::collections::HashSet;

use serde_json::Value;

use crate::models::{ChatMessage, SendStatus};

const KNOWN_CONTROL_BOTS: &[&str] = &[
    "confluo_ai",
    "confluo-ai",
    "whatsappbot",
    "telegrambot",
    "signalbot",
    "discordbot",
    "slackbot",
    "instagrambot",
    "facebookbot",
    "metabot",
    "linkedinbot",
    "gmessagesbot",
    "imessagebot",
    "twitterbot",
    "xbot",
    "heisenbridge",
];

pub fn is_control_bot_user_id(user_id: &str) -> bool {
    let localpart = user_id
        .trim_start_matches('@')
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if localpart.is_empty() {
        return false;
    }
    KNOWN_CONTROL_BOTS.contains(&localpart.as_str()) || localpart.ends_with("bot")
}

pub fn is_external_reader(user_id: &str, self_user_id: &str) -> bool {
    if user_id.is_empty() || user_id == self_user_id {
        return false;
    }
    !is_control_bot_user_id(user_id)
}

/// Extracts `(event_id, reader_user_id)` pairs for `m.read` receipts from non-self, non-bot users.
pub fn extract_read_receipt_entries(
    ephemeral_events: &[Value],
    self_user_id: &str,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for ev in ephemeral_events {
        if ev.get("type").and_then(|v| v.as_str()) != Some("m.receipt") {
            continue;
        }
        let Some(content) = ev.get("content").and_then(|v| v.as_object()) else {
            continue;
        };
        for (event_id, receipt_types) in content {
            let Some(m_read) = receipt_types.get("m.read").and_then(|v| v.as_object()) else {
                continue;
            };
            for reader in m_read.keys() {
                if is_external_reader(reader, self_user_id) {
                    out.push((event_id.clone(), reader.clone()));
                }
            }
        }
    }
    out
}

/// Extracts event IDs that have an `m.read` receipt from any non-self, non-bot user.
pub fn extract_read_receipt_event_ids(ephemeral_events: &[Value], self_user_id: &str) -> Vec<String> {
    extract_read_receipt_entries(ephemeral_events, self_user_id)
        .into_iter()
        .map(|(event_id, _)| event_id)
        .collect()
}

/// Propagates read status backward to earlier own sent messages within a room timeline.
pub fn apply_read_receipts(messages: &mut [ChatMessage], read_event_ids: &HashSet<String>) {
    if messages.is_empty() || read_event_ids.is_empty() {
        return;
    }
    let Some(watermark) = messages
        .iter()
        .rposition(|m| {
            m.is_read_by_others
                || m.event_id
                    .as_deref()
                    .is_some_and(|eid| read_event_ids.contains(eid))
        })
    else {
        return;
    };

    for msg in messages.iter_mut().take(watermark + 1) {
        if msg.is_own && msg.send_status == SendStatus::Sent {
            msg.is_read_by_others = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MessageKind;

    fn sample_msg(event_id: &str, is_own: bool, send_status: SendStatus) -> ChatMessage {
        ChatMessage {
            id: event_id.to_string(),
            event_id: Some(event_id.to_string()),
            sender_id: if is_own { "@me:ex".into() } else { "@alice:ex".into() },
            sender_name: "User".into(),
            sender_avatar_url: None,
            is_own,
            timestamp_ms: 1000,
            body: "hello".into(),
            kind: MessageKind::Text,
            media_url: None,
            mime_type: None,
            filename: None,
            reply_to_event_id: None,
            reply_to_body: None,
            reply_to_sender: None,
            reactions: vec![],
            send_status,
            is_edited: false,
            is_read_by_others: false,
            room_id: "!r:ex".into(),
            network: None,
        }
    }

    #[test]
    fn filters_self_and_control_bots() {
        assert!(!is_external_reader("@me:ex", "@me:ex"));
        assert!(!is_external_reader("@whatsappbot:ex", "@me:ex"));
        assert!(!is_external_reader("@confluo_ai:ex", "@me:ex"));
        assert!(is_external_reader("@alice:ex", "@me:ex"));
        assert!(is_external_reader("@whatsapp_393331234567:ex", "@me:ex"));
    }

    #[test]
    fn extracts_m_read_events_from_ephemeral_payload() {
        let events = vec![serde_json::json!({
            "type": "m.receipt",
            "content": {
                "$ev1": { "m.read": { "@me:ex": { "ts": 10 }, "@whatsappbot:ex": { "ts": 11 } } },
                "$ev2": { "m.read": { "@alice:ex": { "ts": 12 } } }
            }
        })];
        let ids = extract_read_receipt_event_ids(&events, "@me:ex");
        assert_eq!(ids, vec!["$ev2".to_string()]);
    }

    #[test]
    fn propagates_read_status_to_earlier_own_sent_messages() {
        let mut msgs = vec![
            sample_msg("$1", true, SendStatus::Sent),
            sample_msg("$2", false, SendStatus::Sent),
            sample_msg("$3", true, SendStatus::Sent),
            sample_msg("$4", true, SendStatus::Sending),
        ];
        let read: HashSet<String> = ["$2".to_string()].into_iter().collect();
        apply_read_receipts(&mut msgs, &read);
        assert!(msgs[0].is_read_by_others);
        assert!(!msgs[1].is_read_by_others);
        assert!(!msgs[2].is_read_by_others);
        assert!(!msgs[3].is_read_by_others);
    }
}
