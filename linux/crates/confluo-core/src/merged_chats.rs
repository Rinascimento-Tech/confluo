use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{BridgeNetwork, ChatMessage, ChatRoomSummary};

pub const MERGED_ROOM_ID_PREFIX: &str = "merge:";
pub const MERGED_CHATS_ACCOUNT_DATA_TYPE: &str = "it.farnararo.confluo.merged_chats";
pub const MERGE_INACTIVITY_THRESHOLD_MS: i64 = 30 * 60 * 1000;

pub fn is_merged_room_id(room_id: &str) -> bool {
    room_id.starts_with(MERGED_ROOM_ID_PREFIX)
}

pub fn merged_room_id_for(group_id: &str) -> String {
    format!("{MERGED_ROOM_ID_PREFIX}{group_id}")
}

pub fn extract_merged_group_id(room_id: &str) -> Option<&str> {
    room_id.strip_prefix(MERGED_ROOM_ID_PREFIX)
}

fn default_true() -> bool {
    true
}

/// Wire-compatible with Android's `it.farnararo.confluo.model.MergedChatGroup`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedChatGroup {
    pub id: String,
    #[serde(default)]
    pub custom_name: String,
    #[serde(default)]
    pub room_ids: Vec<String>,
    #[serde(default)]
    pub default_room_id: Option<String>,
    #[serde(default)]
    pub updated_at_ms: i64,
    #[serde(default)]
    pub is_auto_merged: bool,
    #[serde(default)]
    pub auto_merge_key: Option<String>,
}

/// Wire-compatible with Android's `it.farnararo.confluo.model.MergedChatsPayload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergedChatsPayload {
    #[serde(default)]
    pub groups: Vec<MergedChatGroup>,
    #[serde(default)]
    pub dismissed_suggestion_keys: Vec<String>,
    #[serde(default = "default_true")]
    pub auto_merge_enabled: bool,
    #[serde(default)]
    pub excluded_auto_merge_keys: Vec<String>,
    #[serde(default)]
    pub updated_at_ms: i64,
}

impl Default for MergedChatsPayload {
    fn default() -> Self {
        Self {
            groups: Vec::new(),
            dismissed_suggestion_keys: Vec::new(),
            auto_merge_enabled: true,
            excluded_auto_merge_keys: Vec::new(),
            updated_at_ms: 0,
        }
    }
}

/// Newer-wins reconciliation matching Android's Matrix account data sync (remote wins ties).
pub fn reconcile_merged_payloads(
    local: &MergedChatsPayload,
    remote: &MergedChatsPayload,
) -> MergedChatsPayload {
    if remote.updated_at_ms >= local.updated_at_ms {
        remote.clone()
    } else {
        local.clone()
    }
}

/// Extracts `it.farnararo.confluo.merged_chats` from a Matrix `/sync` response JSON.
pub fn extract_merged_chats_from_sync(sync_json: &Value) -> Option<MergedChatsPayload> {
    let events = sync_json
        .get("account_data")
        .and_then(|ad| ad.get("events"))
        .and_then(|e| e.as_array())?;
    for ev in events.iter().rev() {
        if ev.get("type").and_then(|t| t.as_str()) == Some(MERGED_CHATS_ACCOUNT_DATA_TYPE) {
            if let Some(content) = ev.get("content") {
                if let Ok(payload) = serde_json::from_value::<MergedChatsPayload>(content.clone()) {
                    return Some(payload);
                }
            }
        }
    }
    None
}

/// Collapses member rooms of each `MergedChatGroup` into a single inbox entry.
/// Email threads are excluded from auto-merged groups (matching Android).
pub fn build_inbox_entries(
    rooms: &[ChatRoomSummary],
    groups: &[MergedChatGroup],
) -> Vec<ChatRoomSummary> {
    if groups.is_empty() || rooms.is_empty() {
        return rooms.to_vec();
    }

    let rooms_by_id: HashMap<&str, &ChatRoomSummary> =
        rooms.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut consumed: HashSet<String> = HashSet::new();
    let mut merged_entries: Vec<ChatRoomSummary> = Vec::new();

    for group in groups {
        let mut seen_ids = HashSet::new();
        let mut members: Vec<&ChatRoomSummary> = Vec::new();
        for rid in &group.room_ids {
            if !seen_ids.insert(rid.as_str()) {
                continue;
            }
            if let Some(room) = rooms_by_id.get(rid.as_str()) {
                if group.is_auto_merged && room.network == BridgeNetwork::Email {
                    continue;
                }
                members.push(*room);
            }
        }
        if members.len() < 2 {
            continue;
        }

        for m in &members {
            consumed.insert(m.id.clone());
        }
        members.sort_by(|a, b| b.last_timestamp_ms.cmp(&a.last_timestamp_ms));
        let latest = members[0];
        let default_room = group
            .default_room_id
            .as_deref()
            .and_then(|def_id| members.iter().copied().find(|m| m.id == def_id))
            .unwrap_or(latest);

        let display_name = {
            let trimmed = group.custom_name.trim();
            if trimmed.is_empty() {
                default_room.display_name.clone()
            } else {
                trimmed.to_string()
            }
        };
        let avatar_url = default_room
            .avatar_url
            .clone()
            .or_else(|| members.iter().find_map(|m| m.avatar_url.clone()));

        let mut member_user_ids = Vec::new();
        let mut seen_users = HashSet::new();
        for m in &members {
            for uid in &m.member_user_ids {
                if seen_users.insert(uid.clone()) {
                    member_user_ids.push(uid.clone());
                }
            }
        }

        let mut merged_networks = Vec::new();
        for m in &members {
            if !merged_networks.contains(&m.network) {
                merged_networks.push(m.network);
            }
        }

        merged_entries.push(ChatRoomSummary {
            id: merged_room_id_for(&group.id),
            display_name,
            last_message: latest.last_message.clone(),
            last_timestamp_ms: latest.last_timestamp_ms,
            unread_count: members.iter().map(|m| m.unread_count).sum(),
            is_marked_unread: members.iter().any(|m| m.is_marked_unread),
            is_encrypted: members.iter().all(|m| m.is_encrypted),
            is_direct: members.iter().all(|m| m.is_direct),
            is_pinned: members.iter().any(|m| m.is_pinned),
            is_low_priority: members.iter().all(|m| m.is_low_priority),
            network: default_room.network,
            avatar_url,
            is_bridge_bot_room: false,
            member_user_ids,
            joined_members_count: members
                .iter()
                .map(|m| m.joined_members_count)
                .max()
                .unwrap_or(2),
            is_whatsapp_status: false,
            merged_group_id: Some(group.id.clone()),
            merged_room_ids: members.iter().map(|m| m.id.clone()).collect(),
            merged_networks,
        });
    }

    let mut out = merged_entries;
    for room in rooms {
        if !consumed.contains(&room.id) {
            out.push(room.clone());
        }
    }
    out.sort_by(|a, b| {
        b.is_pinned
            .cmp(&a.is_pinned)
            .then_with(|| b.last_timestamp_ms.cmp(&a.last_timestamp_ms))
    });
    out
}

/// Interleaves messages from multiple member rooms in ascending chronological order.
pub fn merge_timelines(timelines: &[&[ChatMessage]]) -> Vec<ChatMessage> {
    let mut combined: Vec<ChatMessage> = timelines
        .iter()
        .flat_map(|slice| slice.iter().cloned())
        .collect();
    combined.sort_by(|a, b| {
        a.timestamp_ms
            .cmp(&b.timestamp_ms)
            .then_with(|| a.id.cmp(&b.id))
    });
    combined
}

/// Resolves the outgoing room ID for a merged chat (matching Android's Beeper-style rule).
pub fn resolve_outgoing_room_id(
    member_rooms: &[&ChatRoomSummary],
    default_room_id: Option<&str>,
    latest_message: Option<&ChatMessage>,
    current_target: Option<&str>,
    is_first_resolution: bool,
    now_ms: i64,
) -> Option<String> {
    if member_rooms.is_empty() {
        return None;
    }
    let valid_ids: HashSet<&str> = member_rooms.iter().map(|r| r.id.as_str()).collect();
    let valid_default = default_room_id.filter(|id| valid_ids.contains(id));
    let fallback = valid_default
        .or_else(|| {
            member_rooms
                .iter()
                .max_by_key(|r| r.last_timestamp_ms)
                .map(|r| r.id.as_str())
        })
        .map(String::from);

    if is_first_resolution {
        let Some(latest) = latest_message else {
            return fallback;
        };
        if !valid_ids.contains(latest.room_id.as_str()) {
            return fallback;
        }
        let is_recent = (now_ms - latest.timestamp_ms) <= MERGE_INACTIVITY_THRESHOLD_MS;
        return if is_recent || !latest.is_own {
            Some(latest.room_id.clone())
        } else {
            fallback
        };
    }

    if let Some(latest) = latest_message {
        if !latest.is_own && valid_ids.contains(latest.room_id.as_str()) {
            return Some(latest.room_id.clone());
        }
    }
    current_target
        .filter(|id| valid_ids.contains(id))
        .map(String::from)
        .or(fallback)
}

/// Updates `default_room_id` for a merged group if the group exists and contains `room_id`.
/// Returns `true` if the payload was modified.
pub fn set_group_default_room(
    payload: &mut MergedChatsPayload,
    group_id: &str,
    room_id: &str,
    now_ms: i64,
) -> bool {
    let Some(group) = payload.groups.iter_mut().find(|g| g.id == group_id) else {
        return false;
    };
    if !group.room_ids.iter().any(|id| id == room_id) {
        return false;
    }
    if group.default_room_id.as_deref() == Some(room_id) {
        return false;
    }
    group.default_room_id = Some(room_id.to_string());
    group.updated_at_ms = now_ms;
    payload.updated_at_ms = now_ms;
    true
}

pub fn load_merged_chats_file(path: &Path) -> MergedChatsPayload {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return MergedChatsPayload::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_merged_chats_file(path: &Path, payload: &MergedChatsPayload) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(payload)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{MessageKind, SendStatus};

    fn room(id: &str, name: &str, net: BridgeNetwork, ts: i64, unread: u32) -> ChatRoomSummary {
        ChatRoomSummary {
            id: id.into(),
            display_name: name.into(),
            last_message: format!("msg {id}"),
            last_timestamp_ms: ts,
            unread_count: unread,
            is_marked_unread: false,
            is_encrypted: false,
            is_direct: true,
            is_pinned: false,
            is_low_priority: false,
            network: net,
            avatar_url: None,
            is_bridge_bot_room: false,
            member_user_ids: vec![],
            joined_members_count: 2,
            is_whatsapp_status: false,
            merged_group_id: None,
            merged_room_ids: vec![],
            merged_networks: vec![],
        }
    }

    fn msg(id: &str, room_id: &str, ts: i64, is_own: bool) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            event_id: Some(id.into()),
            sender_id: "@alice:ex".into(),
            sender_name: "Alice".into(),
            sender_avatar_url: None,
            is_own,
            timestamp_ms: ts,
            body: id.into(),
            kind: MessageKind::Text,
            media_url: None,
            mime_type: None,
            filename: None,
            reply_to_event_id: None,
            reply_to_body: None,
            reply_to_sender: None,
            reactions: vec![],
            send_status: SendStatus::Sent,
            is_edited: false,
            is_read_by_others: false,
            room_id: room_id.into(),
            network: Some(BridgeNetwork::WhatsApp),
        }
    }

    #[test]
    fn android_json_wire_compatibility() {
        let android_json = serde_json::json!({
            "account_data": {
                "events": [
                    {
                        "type": "it.farnararo.confluo.merged_chats",
                        "content": {
                            "groups": [
                                {
                                    "id": "grp-1",
                                    "customName": "Mario Rossi",
                                    "roomIds": ["!wa:ex", "!tg:ex"],
                                    "defaultRoomId": "!wa:ex",
                                    "updatedAtMs": 1700000001000i64,
                                    "isAutoMerged": false,
                                    "autoMergeKey": null
                                }
                            ],
                            "dismissedSuggestionKeys": ["phone:+39333"],
                            "autoMergeEnabled": true,
                            "excludedAutoMergeKeys": [],
                            "updatedAtMs": 1700000002000i64
                        }
                    }
                ]
            }
        });

        let payload = extract_merged_chats_from_sync(&android_json).unwrap();
        assert_eq!(payload.updated_at_ms, 1700000002000);
        assert_eq!(payload.groups.len(), 1);
        assert_eq!(payload.groups[0].custom_name, "Mario Rossi");
        assert_eq!(payload.groups[0].room_ids, vec!["!wa:ex", "!tg:ex"]);

        let serialized = serde_json::to_value(&payload).unwrap();
        assert_eq!(serialized["updatedAtMs"], 1700000002000i64);
        assert_eq!(serialized["groups"][0]["customName"], "Mario Rossi");
        assert_eq!(serialized["groups"][0]["defaultRoomId"], "!wa:ex");
    }

    #[test]
    fn reconciles_newer_payload() {
        let local = MergedChatsPayload {
            updated_at_ms: 100,
            ..Default::default()
        };
        let remote = MergedChatsPayload {
            updated_at_ms: 200,
            groups: vec![MergedChatGroup {
                id: "g1".into(),
                custom_name: "Alice".into(),
                room_ids: vec!["!a:ex".into(), "!b:ex".into()],
                default_room_id: None,
                updated_at_ms: 200,
                is_auto_merged: false,
                auto_merge_key: None,
            }],
            ..Default::default()
        };
        assert_eq!(reconcile_merged_payloads(&local, &remote).groups.len(), 1);
        assert_eq!(reconcile_merged_payloads(&remote, &local).groups.len(), 1);
    }

    #[test]
    fn aggregates_inbox_and_excludes_email_from_auto_merge() {
        let rooms = vec![
            room("!wa:ex", "Alice", BridgeNetwork::WhatsApp, 100, 2),
            room("!tg:ex", "Alice", BridgeNetwork::Telegram, 300, 1),
            room("!em:ex", "Alice", BridgeNetwork::Email, 400, 5),
        ];
        let groups = vec![
            MergedChatGroup {
                id: "g1".into(),
                custom_name: "".into(),
                room_ids: vec!["!wa:ex".into(), "!tg:ex".into(), "!em:ex".into()],
                default_room_id: Some("!wa:ex".into()),
                updated_at_ms: 500,
                is_auto_merged: true,
                auto_merge_key: Some("name:alice".into()),
            },
        ];
        let entries = build_inbox_entries(&rooms, &groups);
        assert_eq!(entries.len(), 2); // Email stayed unmerged, WA+TG merged
        let merged = entries.iter().find(|e| e.id == "merge:g1").unwrap();
        assert_eq!(merged.unread_count, 3);
        assert_eq!(merged.last_timestamp_ms, 300);
        assert_eq!(merged.merged_room_ids, vec!["!tg:ex", "!wa:ex"]);
    }

    #[test]
    fn interleaves_timelines_chronologically_and_resolves_outgoing() {
        let t1 = vec![msg("$1", "!wa:ex", 100, true), msg("$3", "!wa:ex", 300, false)];
        let t2 = vec![msg("$2", "!tg:ex", 200, false)];
        let merged = merge_timelines(&[&t1, &t2]);
        let ids: Vec<&str> = merged.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["$1", "$2", "$3"]);

        let r1 = room("!wa:ex", "Alice", BridgeNetwork::WhatsApp, 300, 0);
        let r2 = room("!tg:ex", "Alice", BridgeNetwork::Telegram, 200, 0);
        let target = resolve_outgoing_room_id(
            &[&r1, &r2],
            Some("!tg:ex"),
            merged.last(),
            None,
            true,
            350,
        );
        assert_eq!(target.as_deref(), Some("!wa:ex"));
    }

    #[test]
    fn sets_group_default_room_validates_membership_and_timestamps() {
        let mut payload = MergedChatsPayload {
            groups: vec![MergedChatGroup {
                id: "g1".into(),
                custom_name: "Alice".into(),
                room_ids: vec!["!wa:ex".into(), "!tg:ex".into()],
                default_room_id: Some("!wa:ex".into()),
                updated_at_ms: 100,
                is_auto_merged: false,
                auto_merge_key: None,
            }],
            updated_at_ms: 100,
            ..Default::default()
        };

        // Unknown group or non-member room is rejected without mutating timestamps.
        assert!(!set_group_default_room(&mut payload, "missing", "!tg:ex", 200));
        assert!(!set_group_default_room(&mut payload, "g1", "!sig:ex", 200));
        assert_eq!(payload.updated_at_ms, 100);

        // Already-default room is a no-op.
        assert!(!set_group_default_room(&mut payload, "g1", "!wa:ex", 200));
        assert_eq!(payload.updated_at_ms, 100);

        // Valid change updates default_room_id and timestamps.
        assert!(set_group_default_room(&mut payload, "g1", "!tg:ex", 300));
        assert_eq!(payload.groups[0].default_room_id.as_deref(), Some("!tg:ex"));
        assert_eq!(payload.groups[0].updated_at_ms, 300);
        assert_eq!(payload.updated_at_ms, 300);
    }
}
