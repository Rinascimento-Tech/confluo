use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const OPTIMISTIC_READ_TTL: Duration = Duration::from_secs(15);
const BRIDGE_SYNC_INITIAL_WAIT: Duration = Duration::from_secs(90);
const BRIDGE_SYNC_MIN_ACTIVE: Duration = Duration::from_secs(20);
const BRIDGE_SYNC_QUIET_AFTER_NEW_ROOM: Duration = Duration::from_secs(12);
const BRIDGE_SYNC_MAX_WINDOW: Duration = Duration::from_secs(180);
const BRIDGE_BURST_PAIR_WINDOW: Duration = Duration::from_secs(10);
const NOTIFICATION_MAX_AGE_MS: u64 = 5 * 60 * 1000;
const NOTIFICATION_BATCH_COLLAPSE_THRESHOLD: usize = 3;

#[derive(Debug, Clone, Copy)]
struct OptimisticReadEntry {
    read_at_last_ts_ms: i64,
    read_at_unread_count: u32,
    expires_at: Instant,
}

/// Suppresses stale unread counts from in-flight `/sync` responses while the
/// homeserver processes a read receipt.
#[derive(Debug, Default)]
pub struct OptimisticReadTracker {
    entries: HashMap<String, OptimisticReadEntry>,
}

impl OptimisticReadTracker {
    pub fn mark_read(&mut self, room_id: &str, last_ts_ms: i64, unread_count: u32) {
        self.mark_read_at(room_id, last_ts_ms, unread_count, Instant::now());
    }

    pub fn mark_read_at(
        &mut self,
        room_id: &str,
        last_ts_ms: i64,
        unread_count: u32,
        now: Instant,
    ) {
        let expires_at = now + OPTIMISTIC_READ_TTL;
        if let Some(existing) = self.entries.get(room_id).copied() {
            if now < existing.expires_at && last_ts_ms <= existing.read_at_last_ts_ms {
                self.entries.insert(
                    room_id.to_string(),
                    OptimisticReadEntry {
                        read_at_last_ts_ms: existing.read_at_last_ts_ms,
                        read_at_unread_count: existing.read_at_unread_count.max(unread_count),
                        expires_at,
                    },
                );
                return;
            }
        }
        self.entries.insert(
            room_id.to_string(),
            OptimisticReadEntry {
                read_at_last_ts_ms: last_ts_ms,
                read_at_unread_count: unread_count,
                expires_at,
            },
        );
    }

    pub fn clear(&mut self, room_id: &str) {
        self.entries.remove(room_id);
    }

    pub fn clear_all(&mut self) {
        self.entries.clear();
    }

    pub fn should_suppress_unread(
        &mut self,
        room_id: &str,
        raw_unread_count: u32,
        raw_is_marked_unread: bool,
        last_ts_ms: i64,
    ) -> bool {
        self.should_suppress_unread_at(
            room_id,
            raw_unread_count,
            raw_is_marked_unread,
            last_ts_ms,
            Instant::now(),
        )
    }

    pub fn should_suppress_unread_at(
        &mut self,
        room_id: &str,
        raw_unread_count: u32,
        raw_is_marked_unread: bool,
        last_ts_ms: i64,
        now: Instant,
    ) -> bool {
        let Some(entry) = self.entries.get(room_id).copied() else {
            return false;
        };
        if now >= entry.expires_at
            || (raw_unread_count == 0 && !raw_is_marked_unread)
            || last_ts_ms > entry.read_at_last_ts_ms
            || raw_unread_count > entry.read_at_unread_count
        {
            self.entries.remove(room_id);
            return false;
        }
        true
    }
}

use confluo_core::{
    BridgeCategory, BridgeNetwork, BridgeNetworkDetector, ChatMessage, ChatRoomSummary, InboxTab,
    MatrixHttpClient, SessionCredentials, SttClient, SyncBatch, SyncStatus, UserSearchHit,
    UserSettings,
};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct PendingAttachment {
    pub filename: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// Events delivered from background Tokio tasks to the GTK4 main loop.
#[derive(Debug, Clone)]
pub enum UiEvent {
    LoginSucceeded(SessionCredentials),
    LoginFailed(String),
    SessionRestored(Option<SessionCredentials>),
    SyncStatusChanged(SyncStatus),
    SyncBatchReceived(SyncBatch),
    OlderMessagesLoaded {
        room_id: String,
        messages: Vec<ChatMessage>,
        prev_batch: Option<String>,
    },
    UserSearchResults(Vec<UserSearchHit>),
    RoomOpened(String),
    ErrorToast(String),
    InfoToast(String),
    StageAttachment(PendingAttachment),
    TranscriptionReady {
        event_id: String,
        text: String,
    },
    TranscriptionFailed {
        event_id: String,
        error: String,
    },
    SourceWizardRoomReady {
        network: BridgeNetwork,
        room_id: String,
    },
    SourceWizardQrReady {
        network: BridgeNetwork,
        bytes: Vec<u8>,
    },
    SourceWizardError {
        network: BridgeNetwork,
        message: String,
    },
    NetworkChatsCleared,
    LoggedOut,
    SessionEnded {
        message: String,
        homeserver: Option<String>,
        user_id: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub enum ComposerMode {
    Normal,
    Reply {
        room_id: String,
        event_id: String,
        sender: String,
        preview: String,
    },
    Edit {
        room_id: String,
        event_id: String,
        original_body: String,
    },
}

pub struct AppData {
    pub credentials: Option<SessionCredentials>,
    pub sync_status: SyncStatus,
    pub rooms: HashMap<String, ChatRoomSummary>,
    pub timelines: HashMap<String, Vec<ChatMessage>>,
    pub prev_batches: HashMap<String, String>,
    pub typing_users: HashMap<String, Vec<String>>,
    pub read_receipt_events_by_room: HashMap<String, HashSet<(String, String)>>,
    pub merged_chats: confluo_core::merged_chats::MergedChatsPayload,
    pub selected_room_id: Option<String>,
    pub active_outgoing_room_id: Option<String>,
    pub active_tab: InboxTab,
    pub active_network_filter: Option<BridgeNetwork>,
    pub search_query: String,
    pub composer_mode: ComposerMode,
    pub settings: UserSettings,
    pub sync_generation: u64,
    pub optimistic_reads: OptimisticReadTracker,
    pub transcriptions: HashMap<String, String>,
    pub transcribing_events: HashSet<String>,
    pub transcription_errors: HashMap<String, String>,
    pub own_bridge_ghost_ids: HashSet<String>,
    pub confirmed_own_custom_ghosts: HashSet<String>,
    pub disconnected_networks: HashSet<BridgeNetwork>,
    pub hidden_leaving_room_ids: HashMap<BridgeNetwork, HashSet<String>>,
    pub bridge_cleanup_generation: HashMap<BridgeNetwork, u64>,
    pub has_completed_initial_sync: bool,
    pub bridge_sync_started: HashMap<BridgeNetwork, Instant>,
    pub bridge_last_room_at: HashMap<BridgeNetwork, Instant>,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            credentials: None,
            sync_status: SyncStatus::Disconnected,
            rooms: HashMap::new(),
            timelines: HashMap::new(),
            prev_batches: HashMap::new(),
            typing_users: HashMap::new(),
            read_receipt_events_by_room: HashMap::new(),
            merged_chats: confluo_core::merged_chats::load_merged_chats_file(&Self::merged_chats_path()),
            selected_room_id: None,
            active_outgoing_room_id: None,
            active_tab: InboxTab::Inbox,
            active_network_filter: None,
            search_query: String::new(),
            composer_mode: ComposerMode::Normal,
            settings: UserSettings::load(),
            sync_generation: 0,
            optimistic_reads: OptimisticReadTracker::default(),
            transcriptions: HashMap::new(),
            transcribing_events: HashSet::new(),
            transcription_errors: HashMap::new(),
            own_bridge_ghost_ids: HashSet::new(),
            confirmed_own_custom_ghosts: HashSet::new(),
            disconnected_networks: HashSet::new(),
            hidden_leaving_room_ids: HashMap::new(),
            bridge_cleanup_generation: HashMap::new(),
            has_completed_initial_sync: false,
            bridge_sync_started: HashMap::new(),
            bridge_last_room_at: HashMap::new(),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SyncApplyOutcome {
    pub notifications: Vec<(String, String, String)>,
    pub room_list_changed: bool,
    pub active_chat_changed: bool,
    pub active_chat_has_new_messages: bool,
}

impl AppData {
    fn homeserver_domain(&self) -> String {
        self.credentials
            .as_ref()
            .map(|c| c.homeserver_domain().to_string())
            .unwrap_or_default()
    }

    /// Recomputes the user's own bridge ghost IDs from DM rooms and updates `is_own`
    /// retroactively on all cached timeline messages.
    /// Returns the set of room IDs whose timeline messages changed.
    pub fn refresh_own_bridge_ghosts(&mut self) -> HashSet<String> {
        let domain = self.homeserver_domain();
        if domain.is_empty() {
            return HashSet::new();
        }
        let current_user_id = self
            .credentials
            .as_ref()
            .map(|c| c.user_id.as_str())
            .unwrap_or("");

        for msgs in self.timelines.values() {
            for msg in msgs {
                if BridgeNetworkDetector::is_own_custom_bridge_ghost(
                    &msg.sender_id,
                    Some(&msg.sender_name),
                    &domain,
                ) {
                    self.confirmed_own_custom_ghosts
                        .insert(msg.sender_id.clone());
                }
            }
        }

        let mut dm_ghosts_by_network: HashMap<BridgeNetwork, Vec<BTreeSet<String>>> =
            HashMap::new();
        for (room_id, room) in &self.rooms {
            // Direct rooms can hold up to 5 members / 3 non-bot ghosts when a bridge migrates
            // between two own ghost IDs (e.g. WhatsApp phone + LID); keep non-direct rooms tighter
            // so small group chats cannot promote a shared contact as an own ghost.
            let max_joined = if room.is_direct { 5 } else { 4 };
            let max_non_bot = if room.is_direct { 3 } else { 2 };
            if !(2..=max_joined).contains(&room.joined_members_count) {
                continue;
            }
            let mut candidates: HashSet<&str> = HashSet::new();
            for uid in &room.member_user_ids {
                candidates.insert(uid.as_str());
            }
            if let Some(msgs) = self.timelines.get(room_id) {
                for msg in msgs {
                    candidates.insert(msg.sender_id.as_str());
                }
            }
            let non_bot: Vec<&str> = candidates
                .into_iter()
                .filter(|uid| {
                    let localpart = uid
                        .strip_prefix('@')
                        .unwrap_or(uid)
                        .split(':')
                        .next()
                        .unwrap_or("")
                        .to_lowercase();
                    *uid != current_user_id
                        && !BridgeNetworkDetector::is_bridge_bot_user_id(uid, &domain)
                        && localpart != "subito_subito"
                })
                .collect();
            if !(1..=max_non_bot).contains(&non_bot.len()) {
                continue;
            }
            let mut ghosts_by_net: HashMap<BridgeNetwork, BTreeSet<String>> = HashMap::new();
            for uid in non_bot {
                if let Some(net) = BridgeNetworkDetector::detect_bridge_ghost_network(uid, &domain)
                {
                    ghosts_by_net
                        .entry(net)
                        .or_default()
                        .insert(uid.to_string());
                }
            }
            for (net, ghosts) in ghosts_by_net {
                dm_ghosts_by_network.entry(net).or_default().push(ghosts);
            }
        }

        let mut detected = BridgeNetworkDetector::find_own_bridge_ghost_ids(&dm_ghosts_by_network);
        detected.extend(self.confirmed_own_custom_ghosts.iter().cloned());
        self.own_bridge_ghost_ids = detected;

        let mut changed_rooms = HashSet::new();
        for (room_id, msgs) in self.timelines.iter_mut() {
            for msg in msgs.iter_mut() {
                if !msg.is_own
                    && (self.own_bridge_ghost_ids.contains(&msg.sender_id)
                        || BridgeNetworkDetector::is_own_custom_bridge_ghost(
                            &msg.sender_id,
                            Some(&msg.sender_name),
                            &domain,
                        ))
                {
                    msg.is_own = true;
                    changed_rooms.insert(room_id.clone());
                }
            }
        }
        changed_rooms
    }
    /// Immediately clears unread state for `room_id` and suppresses stale `/sync` counts.
    pub fn mark_room_read_optimistically(&mut self, room_id: &str) {
        let (last_ts, unread) = self
            .rooms
            .get(room_id)
            .map(|r| (r.last_timestamp_ms, r.unread_count))
            .unwrap_or((0, 0));
        self.optimistic_reads.mark_read(room_id, last_ts, unread);
        if let Some(r) = self.rooms.get_mut(room_id) {
            r.unread_count = 0;
            r.is_marked_unread = false;
        }
    }

    pub fn mark_bridge_syncing(&mut self, network: BridgeNetwork) {
        if network == BridgeNetwork::Matrix {
            return;
        }
        let now = Instant::now();
        self.bridge_sync_started.insert(network, now);
        self.bridge_last_room_at.remove(&network);
    }

    pub fn network_chat_count(&self, network: BridgeNetwork) -> usize {
        self.rooms
            .values()
            .filter(|r| r.network == network && !r.is_bridge_bot_room && !r.is_whatsapp_status)
            .count()
    }

    pub fn is_network_syncing(&self, network: BridgeNetwork) -> bool {
        let Some(&started) = self.bridge_sync_started.get(&network) else {
            return false;
        };
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= BRIDGE_SYNC_MAX_WINDOW {
            return false;
        }
        if let Some(&last_room) = self.bridge_last_room_at.get(&network) {
            if last_room >= started {
                return now.saturating_duration_since(last_room) < BRIDGE_SYNC_QUIET_AFTER_NEW_ROOM
                    || elapsed < BRIDGE_SYNC_MIN_ACTIVE;
            }
        }
        elapsed < BRIDGE_SYNC_MIN_ACTIVE
            || (self.network_chat_count(network) == 0 && elapsed < BRIDGE_SYNC_INITIAL_WAIT)
    }

    pub fn active_syncing_networks(&self) -> Vec<(BridgeNetwork, usize)> {
        let mut out: Vec<(BridgeNetwork, usize)> = self
            .bridge_sync_started
            .keys()
            .copied()
            .filter(|&net| self.is_network_syncing(net))
            .map(|net| (net, self.network_chat_count(net)))
            .collect();
        out.sort_by_key(|(net, _)| net.display_name());
        out
    }

    pub fn is_bot_logout_confirmation(msg: &str) -> bool {
        let lower = msg.trim().to_lowercase();
        lower.contains("successfully logged out")
            || lower.contains("you have been logged out")
            || lower.contains("logout successful")
            || lower == "logged out"
            || lower.starts_with("logged out ")
            || lower.contains("deleted login")
            || lower.contains("removed login")
    }

    pub fn is_bot_logout_message(msg: &str) -> bool {
        let lower = msg.trim().to_lowercase();
        Self::is_bot_logout_confirmation(msg)
            || lower.contains("not logged in")
            || lower.contains("no logins")
            || lower.contains("no usable logins")
            || lower.contains("no active logins")
            || lower.contains("don't have any logins")
            || lower.contains("have no logins")
            || ((lower.contains("your logins:") || lower.contains("logout <login id>"))
                && confluo_core::source_wizard::has_no_listed_logins(msg))
    }

    /// Returns non-AI bridge networks whose management bot room confirms a logout
    /// while orphaned portal chats still exist in `self.rooms`.
    pub fn networks_with_orphaned_logout_chats(&self) -> Vec<BridgeNetwork> {
        let mut logged_out_nets: HashSet<BridgeNetwork> = HashSet::new();
        for room in self.rooms.values() {
            if room.is_bridge_bot_room
                && room.network != BridgeNetwork::Matrix
                && room.network.category() != BridgeCategory::Ai
                && Self::is_bot_logout_confirmation(&room.last_message)
            {
                logged_out_nets.insert(room.network);
            }
        }
        if logged_out_nets.is_empty() {
            return Vec::new();
        }
        logged_out_nets
            .into_iter()
            .filter(|&net| {
                self.rooms
                    .values()
                    .any(|r| r.network == net && !r.is_bridge_bot_room)
            })
            .collect()
    }

    pub fn is_room_hidden_leaving(&self, room_id: &str) -> bool {
        self.hidden_leaving_room_ids
            .values()
            .any(|set| set.contains(room_id))
    }

    pub fn mark_network_reconnected(&mut self, network: BridgeNetwork) {
        self.disconnected_networks.remove(&network);
        self.hidden_leaving_room_ids.remove(&network);
        let gen = self.bridge_cleanup_generation.entry(network).or_insert(0);
        *gen = gen.wrapping_add(1);
    }

    /// Immediately removes all chats belonging to a disconnected bridge from local state
    /// (keeping the management bot room for non-AI bridges so re-linking works) and returns
    /// `(room_ids, cleanup_generation)` so the caller can leave & forget them on the homeserver
    /// in the background and abort cleanly if the bridge is re-linked.
    pub fn clear_network_chats(&mut self, network: BridgeNetwork) -> (Vec<String>, u64) {
        let cleanup_gen = {
            let gen = self.bridge_cleanup_generation.entry(network).or_insert(0);
            *gen = gen.wrapping_add(1);
            *gen
        };
        let to_remove: Vec<String> = self
            .rooms
            .values()
            .filter(|r| {
                r.network == network
                    && (network.category() == BridgeCategory::Ai || !r.is_bridge_bot_room)
            })
            .map(|r| r.id.clone())
            .collect();

        let hidden_set = self.hidden_leaving_room_ids.entry(network).or_default();
        for rid in &to_remove {
            self.rooms.remove(rid);
            self.timelines.remove(rid);
            self.prev_batches.remove(rid);
            self.typing_users.remove(rid);
            self.read_receipt_events_by_room.remove(rid);
            self.optimistic_reads.clear(rid);
            hidden_set.insert(rid.clone());
        }
        if let Some(ref sel) = self.selected_room_id {
            if to_remove.iter().any(|r| r == sel) {
                self.selected_room_id = None;
            }
        }
        if self.active_network_filter == Some(network) {
            self.active_network_filter = None;
        }
        self.bridge_sync_started.remove(&network);
        self.bridge_last_room_at.remove(&network);
        (to_remove, cleanup_gen)
    }

    /// Merge an incoming `/sync` delta into the in-memory room & timeline store.
    pub fn apply_sync_batch(&mut self, batch: SyncBatch) -> SyncApplyOutcome {
        let active_member_ids: HashSet<String> = self
            .selected_room_id
            .as_deref()
            .map(|sel| {
                let mut set = HashSet::new();
                if let Some(group_id) =
                    confluo_core::merged_chats::extract_merged_group_id(sel)
                {
                    if let Some(group) =
                        self.merged_chats.groups.iter().find(|g| g.id == group_id)
                    {
                        set.extend(group.room_ids.iter().cloned());
                    }
                }
                set.insert(sel.to_string());
                set
            })
            .unwrap_or_default();

        let is_initial = !self.has_completed_initial_sync;
        let mut room_list_changed = is_initial;
        let mut active_chat_changed = is_initial && !active_member_ids.is_empty();
        let mut active_chat_has_new_messages = false;

        for left_id in &batch.left_room_ids {
            if self.rooms.remove(left_id).is_some() {
                room_list_changed = true;
            }
            self.timelines.remove(left_id);
            self.prev_batches.remove(left_id);
            self.typing_users.remove(left_id);
            self.read_receipt_events_by_room.remove(left_id);
            self.optimistic_reads.clear(left_id);
            for set in self.hidden_leaving_room_ids.values_mut() {
                set.remove(left_id);
            }
            if active_member_ids.contains(left_id) {
                active_chat_changed = true;
            }
            if self.selected_room_id.as_deref() == Some(left_id.as_str()) {
                self.selected_room_id = None;
                active_chat_changed = true;
            }
        }

        let now_instant = Instant::now();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let mut new_rooms_per_network: HashMap<BridgeNetwork, usize> = HashMap::new();
        if !is_initial {
            for incoming in &batch.rooms {
                if !self.rooms.contains_key(&incoming.id)
                    && !incoming.is_bridge_bot_room
                    && !incoming.is_whatsapp_status
                    && incoming.network != BridgeNetwork::Matrix
                {
                    *new_rooms_per_network.entry(incoming.network).or_insert(0) += 1;
                }
            }
            for (&net, &count) in &new_rooms_per_network {
                if !self.disconnected_networks.contains(&net) {
                    let recent_prev = self
                        .bridge_last_room_at
                        .get(&net)
                        .map(|&prev| {
                            now_instant.saturating_duration_since(prev) < BRIDGE_BURST_PAIR_WINDOW
                        })
                        .unwrap_or(false);
                    let active_window = self
                        .bridge_sync_started
                        .get(&net)
                        .map(|&s| now_instant.saturating_duration_since(s) < BRIDGE_SYNC_MAX_WINDOW)
                        .unwrap_or(false);
                    if (count >= 2 || recent_prev) && !active_window {
                        self.bridge_sync_started.insert(net, now_instant);
                    }
                    self.bridge_last_room_at.insert(net, now_instant);
                }
            }
        }

        let mut notifications = Vec::new();
        let mut skipped_room_ids: HashSet<String> = HashSet::new();
        for mut incoming in batch.rooms {
            let room_id = incoming.id.clone();
            let (existing_is_bot_room, existing_network) = self
                .rooms
                .get(&room_id)
                .map(|r| (r.is_bridge_bot_room, r.network))
                .unwrap_or((false, BridgeNetwork::Matrix));
            let effective_is_bot_room = incoming.is_bridge_bot_room || existing_is_bot_room;
            let effective_network = if incoming.network != BridgeNetwork::Matrix {
                incoming.network
            } else {
                existing_network
            };
            if self.is_room_hidden_leaving(&room_id)
                || (!effective_is_bot_room
                    && effective_network != BridgeNetwork::Matrix
                    && self.disconnected_networks.contains(&effective_network))
            {
                skipped_room_ids.insert(room_id);
                continue;
            }
            let was_new_room = !self.rooms.contains_key(&room_id);
            let prev_unread = self.rooms.get(&room_id).map(|r| r.unread_count).unwrap_or(0);
            let existing_ts = self
                .rooms
                .get(&room_id)
                .map(|r| r.last_timestamp_ms)
                .unwrap_or(0);
            let existing_marked = self
                .rooms
                .get(&room_id)
                .map(|r| r.is_marked_unread)
                .unwrap_or(false);
            let effective_ts = incoming.last_timestamp_ms.max(existing_ts);
            let suppress = self.optimistic_reads.should_suppress_unread(
                &room_id,
                incoming.unread_count,
                existing_marked || incoming.is_marked_unread,
                effective_ts,
            );
            if let Some(existing) = self.rooms.get_mut(&room_id) {
                let before_display_name = existing.display_name.clone();
                let before_last_message = existing.last_message.clone();
                let before_last_ts = existing.last_timestamp_ms;
                let before_unread = existing.unread_count;
                let before_marked = existing.is_marked_unread;
                let before_encrypted = existing.is_encrypted;
                let before_pinned = existing.is_pinned;
                let before_low_priority = existing.is_low_priority;
                let before_network = existing.network;
                let before_avatar = existing.avatar_url.clone();
                let before_bot_room = existing.is_bridge_bot_room;
                let before_wa_status = existing.is_whatsapp_status;
                let before_joined_count = existing.joined_members_count;

                if !incoming.display_name.is_empty() && incoming.display_name != room_id {
                    existing.display_name = incoming.display_name.clone();
                }
                if !incoming.last_message.is_empty() {
                    existing.last_message = incoming.last_message.clone();
                }
                if incoming.last_timestamp_ms > existing.last_timestamp_ms {
                    existing.last_timestamp_ms = incoming.last_timestamp_ms;
                }
                if suppress {
                    existing.unread_count = 0;
                    existing.is_marked_unread = false;
                } else {
                    existing.unread_count = incoming.unread_count;
                }
                existing.is_encrypted = existing.is_encrypted || incoming.is_encrypted;
                if batch.tagged_room_ids.contains(&room_id) {
                    existing.is_pinned = incoming.is_pinned;
                    existing.is_low_priority = incoming.is_low_priority;
                }
                if incoming.network != BridgeNetwork::Matrix {
                    existing.network = incoming.network;
                }
                if incoming.avatar_url.is_some() {
                    existing.avatar_url = incoming.avatar_url;
                }
                existing.is_bridge_bot_room =
                    existing.is_bridge_bot_room || incoming.is_bridge_bot_room;
                existing.is_whatsapp_status =
                    existing.is_whatsapp_status || incoming.is_whatsapp_status;
                if !incoming.member_user_ids.is_empty() {
                    for uid in incoming.member_user_ids {
                        if !existing.member_user_ids.contains(&uid) {
                            existing.member_user_ids.push(uid);
                        }
                    }
                }
                if incoming.joined_members_count > 0 {
                    existing.joined_members_count = incoming.joined_members_count;
                }

                if existing.display_name != before_display_name
                    || existing.last_message != before_last_message
                    || existing.last_timestamp_ms != before_last_ts
                    || existing.unread_count != before_unread
                    || existing.is_marked_unread != before_marked
                    || existing.is_pinned != before_pinned
                    || existing.is_low_priority != before_low_priority
                    || existing.network != before_network
                    || existing.avatar_url != before_avatar
                    || existing.is_bridge_bot_room != before_bot_room
                    || existing.is_whatsapp_status != before_wa_status
                {
                    room_list_changed = true;
                }
                if active_member_ids.contains(&room_id)
                    && (existing.display_name != before_display_name
                        || existing.unread_count != before_unread
                        || existing.is_marked_unread != before_marked
                        || existing.is_encrypted != before_encrypted
                        || existing.network != before_network
                        || existing.is_bridge_bot_room != before_bot_room
                        || existing.joined_members_count != before_joined_count)
                {
                    active_chat_changed = true;
                }
            } else {
                if suppress {
                    incoming.unread_count = 0;
                    incoming.is_marked_unread = false;
                }
                self.rooms.insert(room_id.clone(), incoming);
                room_list_changed = true;
                if active_member_ids.contains(&room_id) {
                    active_chat_changed = true;
                }
            }

            if !is_initial {
                if let Some(room) = self.rooms.get(&room_id) {
                    let is_stale_backfill = room.last_timestamp_ms > 0
                        && now_ms.saturating_sub(room.last_timestamp_ms as u64)
                            > NOTIFICATION_MAX_AGE_MS;
                    let is_bridge_burst = self.is_network_syncing(room.network)
                        || (was_new_room
                            && new_rooms_per_network
                                .get(&room.network)
                                .copied()
                                .unwrap_or(0)
                                >= 2);
                    if room.unread_count > prev_unread
                        && !room.is_low_priority
                        && !room.is_whatsapp_status
                        && !room.is_bridge_bot_room
                        && !is_stale_backfill
                        && !is_bridge_burst
                        && !self.is_room_in_active_selection(&room_id)
                        && !room.last_message.is_empty()
                    {
                        notifications.push((
                            room_id.clone(),
                            room.display_name.clone(),
                            room.last_message.clone(),
                        ));
                    }
                }
            }
        }

        for (room_id, mut new_msgs) in batch.timelines {
            if skipped_room_ids.contains(&room_id) || self.is_room_hidden_leaving(&room_id) {
                continue;
            }
            let bot_room_network = self
                .rooms
                .get(&room_id)
                .filter(|r| r.is_bridge_bot_room)
                .map(|r| r.network);
            if let Some(net) = bot_room_network {
                if !is_initial {
                    let has_login = new_msgs.iter().any(|msg| {
                        if msg.is_own {
                            return false;
                        }
                        let lower = msg.body.to_lowercase();
                        lower.contains("successfully logged in") || lower.contains("logged in as")
                    });
                    if has_login {
                        self.mark_network_reconnected(net);
                    }
                }
            }
            let is_active_room = active_member_ids.contains(&room_id);
            let entry = self.timelines.entry(room_id).or_default();
            for msg in new_msgs.drain(..) {
                if let Some(existing) = entry
                    .iter_mut()
                    .find(|m| m.event_id.is_some() && m.event_id == msg.event_id)
                {
                    if *existing != msg {
                        *existing = msg;
                        if is_active_room {
                            active_chat_changed = true;
                        }
                    }
                } else {
                    entry.push(msg);
                    if is_active_room {
                        active_chat_changed = true;
                        active_chat_has_new_messages = true;
                    }
                }
            }
            entry.sort_by_key(|m| m.timestamp_ms);
        }

        let ghost_changed_rooms = self.refresh_own_bridge_ghosts();
        if ghost_changed_rooms.iter().any(|rid| active_member_ids.contains(rid)) {
            active_chat_changed = true;
        }

        // Clear unread_count when the latest message in a room is from our own bridge ghost.
        for (room_id, room) in self.rooms.iter_mut() {
            if room.unread_count > 0
                && self
                    .timelines
                    .get(room_id)
                    .and_then(|msgs| msgs.last())
                    .map(|m| m.is_own)
                    .unwrap_or(false)
            {
                room.unread_count = 0;
                room_list_changed = true;
                if active_member_ids.contains(room_id) {
                    active_chat_changed = true;
                }
            }
        }

        // Drop notifications for rooms whose latest message is actually from our own bridge ghost.
        notifications.retain(|(room_id, _, _)| {
            self.timelines
                .get(room_id)
                .and_then(|msgs| msgs.last())
                .map(|m| !m.is_own)
                .unwrap_or(true)
        });

        if notifications.len() > NOTIFICATION_BATCH_COLLAPSE_THRESHOLD {
            let count = notifications.len();
            notifications.clear();
            notifications.push((
                "confluo-batch".to_string(),
                "Confluo".to_string(),
                format!("{count} nuove conversazioni con messaggi non letti"),
            ));
        }

        self.has_completed_initial_sync = true;

        for (room_id, prev) in batch.prev_batches {
            self.prev_batches.entry(room_id).or_insert(prev);
        }

        for (room_id, users) in batch.typing_users {
            let changed = self
                .typing_users
                .get(&room_id)
                .map(Vec::as_slice)
                .unwrap_or(&[])
                != users.as_slice();
            if changed {
                if active_member_ids.contains(&room_id) {
                    active_chat_changed = true;
                }
                self.typing_users.insert(room_id, users);
            }
        }

        for (room_id, entries) in batch.read_receipt_events {
            self.read_receipt_events_by_room
                .entry(room_id)
                .or_default()
                .extend(entries);
        }

        let receipt_changed_rooms = self.apply_all_read_receipts();
        if receipt_changed_rooms
            .iter()
            .any(|rid| active_member_ids.contains(rid))
        {
            active_chat_changed = true;
        }

        if let Some(remote_merged) = batch.merged_chats_payload {
            let reconciled = confluo_core::merged_chats::reconcile_merged_payloads(
                &self.merged_chats,
                &remote_merged,
            );
            if reconciled != self.merged_chats {
                self.merged_chats = reconciled;
                let _ = confluo_core::merged_chats::save_merged_chats_file(
                    &Self::merged_chats_path(),
                    &self.merged_chats,
                );
                room_list_changed = true;
                if !active_member_ids.is_empty() {
                    active_chat_changed = true;
                }
            }
        }

        SyncApplyOutcome {
            notifications,
            room_list_changed,
            active_chat_changed,
            active_chat_has_new_messages,
        }
    }

    pub fn merged_chats_path() -> std::path::PathBuf {
        gtk4::glib::user_data_dir()
            .join("confluo")
            .join("merged_chats.json")
    }

    pub fn save_merged_chats_locally(&self) {
        let _ = confluo_core::merged_chats::save_merged_chats_file(
            &Self::merged_chats_path(),
            &self.merged_chats,
        );
    }

    pub fn inbox_entries(&self) -> Vec<ChatRoomSummary> {
        let all_rooms: Vec<ChatRoomSummary> = self.rooms.values().cloned().collect();
        confluo_core::merged_chats::build_inbox_entries(&all_rooms, &self.merged_chats.groups)
    }

    pub fn member_room_ids_for_selection(&self, selected_id: &str) -> Vec<String> {
        if let Some(group_id) = confluo_core::merged_chats::extract_merged_group_id(selected_id) {
            if let Some(group) = self.merged_chats.groups.iter().find(|g| g.id == group_id) {
                let valid: Vec<String> = group
                    .room_ids
                    .iter()
                    .filter(|rid| self.rooms.contains_key(rid.as_str()))
                    .cloned()
                    .collect();
                if !valid.is_empty() {
                    return valid;
                }
            }
        }
        if self.rooms.contains_key(selected_id) {
            vec![selected_id.to_string()]
        } else {
            Vec::new()
        }
    }

    pub fn is_room_in_active_selection(&self, room_id: &str) -> bool {
        let Some(ref sel) = self.selected_room_id else {
            return false;
        };
        if sel == room_id {
            return true;
        }
        self.member_room_ids_for_selection(sel)
            .iter()
            .any(|id| id == room_id)
    }

    pub fn resolve_real_outgoing_room_id(&self) -> Option<String> {
        if let Some(ref out) = self.active_outgoing_room_id {
            if !confluo_core::merged_chats::is_merged_room_id(out) && self.rooms.contains_key(out) {
                return Some(out.clone());
            }
        }
        let sel = self.selected_room_id.as_deref()?;
        self.member_room_ids_for_selection(sel).into_iter().next()
    }

    pub fn messages_for_selection(&self, selected_id: &str) -> Vec<ChatMessage> {
        let member_ids = self.member_room_ids_for_selection(selected_id);
        if member_ids.len() <= 1 {
            return member_ids
                .first()
                .and_then(|rid| self.timelines.get(rid))
                .cloned()
                .unwrap_or_default();
        }
        let slices: Vec<&[ChatMessage]> = member_ids
            .iter()
            .filter_map(|rid| self.timelines.get(rid).map(|v| v.as_slice()))
            .collect();
        confluo_core::merged_chats::merge_timelines(&slices)
    }

    pub fn resolve_outgoing_room_for_selection(
        &self,
        selected_id: &str,
        is_first_resolution: bool,
    ) -> Option<String> {
        let Some(group_id) = confluo_core::merged_chats::extract_merged_group_id(selected_id) else {
            return Some(selected_id.to_string());
        };
        let group = self.merged_chats.groups.iter().find(|g| g.id == group_id)?;
        let member_rooms: Vec<&ChatRoomSummary> = group
            .room_ids
            .iter()
            .filter_map(|rid| self.rooms.get(rid))
            .collect();
        let merged_msgs = self.messages_for_selection(selected_id);
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        confluo_core::merged_chats::resolve_outgoing_room_id(
            &member_rooms,
            group.default_room_id.as_deref(),
            merged_msgs.last(),
            self.active_outgoing_room_id.as_deref(),
            is_first_resolution,
            now_ms,
        )
    }

    pub fn apply_read_receipts_for_room(&mut self, room_id: &str) -> bool {
        let Some(entries) = self.read_receipt_events_by_room.get(room_id) else {
            return false;
        };
        let filtered: HashSet<String> = entries
            .iter()
            .filter(|(_, reader)| !self.own_bridge_ghost_ids.contains(reader))
            .map(|(event_id, _)| event_id.clone())
            .collect();
        if filtered.is_empty() {
            return false;
        }
        if let Some(messages) = self.timelines.get_mut(room_id) {
            let before: Vec<bool> = messages.iter().map(|m| m.is_read_by_others).collect();
            confluo_core::receipts::apply_read_receipts(messages, &filtered);
            return messages
                .iter()
                .zip(before.iter())
                .any(|(m, &was_read)| m.is_read_by_others != was_read);
        }
        false
    }

    pub fn apply_all_read_receipts(&mut self) -> HashSet<String> {
        let room_ids: Vec<String> = self.read_receipt_events_by_room.keys().cloned().collect();
        let mut changed = HashSet::new();
        for room_id in room_ids {
            if self.apply_read_receipts_for_room(&room_id) {
                changed.insert(room_id);
            }
        }
        changed
    }
}

#[derive(Clone)]
pub struct AppContext {
    pub runtime: Arc<Runtime>,
    pub matrix: MatrixHttpClient,
    pub stt: SttClient,
    pub data: Arc<Mutex<AppData>>,
    pub tx: mpsc::UnboundedSender<UiEvent>,
}

impl AppContext {
    pub fn new(tx: mpsc::UnboundedSender<UiEvent>) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("failed to start tokio runtime"),
        );
        Self {
            runtime,
            matrix: MatrixHttpClient::new(),
            stt: SttClient::new(),
            data: Arc::new(Mutex::new(AppData::default())),
            tx,
        }
    }

    pub fn emit(&self, event: UiEvent) {
        let _ = self.tx.send(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimistic_read_suppresses_until_confirmed_or_new_activity() {
        let mut tracker = OptimisticReadTracker::default();
        let t0 = Instant::now();

        tracker.mark_read_at("!a", 5_000, 3, t0);
        assert!(tracker.should_suppress_unread_at("!a", 3, false, 5_000, t0));
        assert!(tracker.should_suppress_unread_at("!a", 0, true, 5_000, t0));

        // Second mark_read with 0 preserves baseline unread_count = 3.
        tracker.mark_read_at("!a", 5_000, 0, t0 + Duration::from_secs(1));
        assert!(tracker.should_suppress_unread_at("!a", 3, false, 5_000, t0 + Duration::from_secs(1)));
        assert!(!tracker.should_suppress_unread_at("!a", 4, false, 5_000, t0 + Duration::from_secs(1)));
    }

    #[test]
    fn optimistic_read_stops_on_newer_timestamp_confirmation_or_ttl() {
        let mut tracker = OptimisticReadTracker::default();
        let t0 = Instant::now();

        tracker.mark_read_at("!a", 5_000, 2, t0);
        assert!(!tracker.should_suppress_unread_at("!a", 1, false, 5_001, t0));

        tracker.mark_read_at("!b", 5_000, 2, t0);
        assert!(!tracker.should_suppress_unread_at("!b", 0, false, 5_000, t0));
        assert!(!tracker.should_suppress_unread_at("!b", 1, false, 5_000, t0));

        tracker.mark_read_at("!c", 5_000, 2, t0);
        assert!(!tracker.should_suppress_unread_at("!c", 2, false, 5_000, t0 + OPTIMISTIC_READ_TTL));
    }

    fn sample_room(id: &str, net: BridgeNetwork, unread: u32, ts_ms: i64) -> ChatRoomSummary {
        ChatRoomSummary {
            id: id.to_string(),
            display_name: format!("Room {id}"),
            last_message: "Ciao!".to_string(),
            last_timestamp_ms: ts_ms,
            unread_count: unread,
            is_marked_unread: false,
            is_encrypted: false,
            is_direct: true,
            is_pinned: false,
            is_low_priority: false,
            network: net,
            avatar_url: None,
            is_bridge_bot_room: false,
            member_user_ids: Vec::new(),
            joined_members_count: 2,
            is_whatsapp_status: false,
            merged_group_id: None,
            merged_room_ids: Vec::new(),
            merged_networks: Vec::new(),
        }
    }

    #[test]
    fn notifications_suppressed_on_initial_sync_and_stale_backfill_and_bridge_sync() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let mut data = AppData::default();

        // 1. Initial sync never fires notifications.
        let initial_notifs = data
            .apply_sync_batch(SyncBatch {
                rooms: vec![sample_room("!r1", BridgeNetwork::WhatsApp, 3, now_ms)],
                ..Default::default()
            })
            .notifications;
        assert!(initial_notifs.is_empty());
        assert!(data.has_completed_initial_sync);

        // 2. Old backfill message (>5m ago) is silent.
        let old_ts = now_ms - 10 * 60 * 1000;
        let stale_notifs = data
            .apply_sync_batch(SyncBatch {
                rooms: vec![sample_room("!r2", BridgeNetwork::Telegram, 1, old_ts)],
                ..Default::default()
            })
            .notifications;
        assert!(stale_notifs.is_empty());

        // 3. Newly linked bridge actively syncing is silent.
        data.mark_bridge_syncing(BridgeNetwork::WhatsApp);
        let bridge_sync_notifs = data
            .apply_sync_batch(SyncBatch {
                rooms: vec![sample_room("!r3", BridgeNetwork::WhatsApp, 2, now_ms)],
                ..Default::default()
            })
            .notifications;
        assert!(bridge_sync_notifs.is_empty());
        assert!(data.is_network_syncing(BridgeNetwork::WhatsApp));

        // 4. Single real-time message on a settled network notifies normally.
        let live_notifs = data
            .apply_sync_batch(SyncBatch {
                rooms: vec![sample_room("!r4", BridgeNetwork::Matrix, 1, now_ms)],
                ..Default::default()
            })
            .notifications;
        assert_eq!(live_notifs.len(), 1);
        assert_eq!(live_notifs[0].0, "!r4");

        // 5. Burst >3 real-time rooms in one batch collapses to 1 summary notification.
        let burst_notifs = data
            .apply_sync_batch(SyncBatch {
                rooms: vec![
                    sample_room("!b1", BridgeNetwork::Matrix, 1, now_ms),
                    sample_room("!b2", BridgeNetwork::Matrix, 1, now_ms),
                    sample_room("!b3", BridgeNetwork::Matrix, 1, now_ms),
                    sample_room("!b4", BridgeNetwork::Matrix, 1, now_ms),
                ],
                ..Default::default()
            })
            .notifications;
        assert_eq!(burst_notifs.len(), 1);
        assert_eq!(burst_notifs[0].0, "confluo-batch");
    }

    #[test]
    fn delta_sync_without_room_tags_keeps_pinned_and_low_priority() {
        let mut data = AppData::default();
        let mut archived = sample_room("!archived", BridgeNetwork::Matrix, 0, 1_000);
        archived.is_pinned = true;
        archived.is_low_priority = true;
        data.apply_sync_batch(SyncBatch {
            rooms: vec![archived],
            tagged_room_ids: HashSet::from(["!archived".to_string()]),
            ..Default::default()
        });

        data.apply_sync_batch(SyncBatch {
            rooms: vec![sample_room("!archived", BridgeNetwork::Matrix, 1, 2_000)],
            ..Default::default()
        });
        let room = data.rooms.get("!archived").expect("room must exist");
        assert!(room.is_pinned);
        assert!(room.is_low_priority);

        data.apply_sync_batch(SyncBatch {
            rooms: vec![sample_room("!archived", BridgeNetwork::Matrix, 0, 3_000)],
            tagged_room_ids: HashSet::from(["!archived".to_string()]),
            ..Default::default()
        });
        let room = data.rooms.get("!archived").expect("room must exist");
        assert!(!room.is_pinned);
        assert!(!room.is_low_priority);
    }

    #[test]
    fn clear_network_chats_hides_bridge_rooms_and_keeps_bot_room() {
        let mut data = AppData::default();
        let mut wa_bot = sample_room("!wa_bot", BridgeNetwork::WhatsApp, 0, 1000);
        wa_bot.is_bridge_bot_room = true;
        let wa_chat = sample_room("!wa_chat", BridgeNetwork::WhatsApp, 1, 2000);
        let tg_chat = sample_room("!tg_chat", BridgeNetwork::Telegram, 1, 2000);

        data.apply_sync_batch(SyncBatch {
            rooms: vec![wa_bot, wa_chat.clone(), tg_chat],
            ..Default::default()
        });
        data.selected_room_id = Some("!wa_chat".into());
        data.active_network_filter = Some(BridgeNetwork::WhatsApp);
        data.disconnected_networks.insert(BridgeNetwork::WhatsApp);

        let (removed, _) = data.clear_network_chats(BridgeNetwork::WhatsApp);
        assert_eq!(removed, vec!["!wa_chat".to_string()]);
        assert!(!data.rooms.contains_key("!wa_chat"));
        assert!(data.rooms.contains_key("!wa_bot"));
        assert!(data.rooms.contains_key("!tg_chat"));
        assert_eq!(data.selected_room_id, None);
        assert_eq!(data.active_network_filter, None);

        // In-flight sync re-delivering the leaving room must not resurrect it.
        data.apply_sync_batch(SyncBatch {
            rooms: vec![wa_chat],
            ..Default::default()
        });
        assert!(!data.rooms.contains_key("!wa_chat"));
    }

    #[test]
    fn bot_logout_message_detects_empty_logins_and_not_logged_in() {
        assert!(AppData::is_bot_logout_message(
            "Usage: `!wa logout <login ID>`\n\nYour logins:"
        ));
        assert!(AppData::is_bot_logout_message(
            "⚠️ Your message was not bridged: You're not logged in (no usable logins found)"
        ));
        assert!(!AppData::is_bot_logout_message(
            "Usage: `!wa logout <login ID>`\n\nYour logins:\n* `393331234567` (Lorenzo)"
        ));
        assert!(!AppData::is_bot_logout_message(
            "Your logins:\n- alice (Alice) - CONNECTED"
        ));
    }

    #[test]
    fn bot_logout_confirmation_ignores_ambiguous_messages() {
        assert!(AppData::is_bot_logout_confirmation(
            "Successfully logged out"
        ));
        assert!(AppData::is_bot_logout_confirmation("Logged out"));
        assert!(!AppData::is_bot_logout_confirmation(
            "⚠️ Your message was not bridged: You're not logged in (no usable logins found)"
        ));
        assert!(!AppData::is_bot_logout_confirmation(
            "Usage: `!wa logout <login ID>`\n\nYour logins:"
        ));
        assert!(!AppData::is_bot_logout_confirmation(
            "Your logins:\n- alice (Alice) - CONNECTED"
        ));
    }

    fn data_with_whatsapp_bot_message(last_message: &str) -> AppData {
        let mut data = AppData::default();
        let mut wa_bot = sample_room("!wa_bot", BridgeNetwork::WhatsApp, 0, 1000);
        wa_bot.is_bridge_bot_room = true;
        wa_bot.last_message = last_message.into();
        let wa_chat = sample_room("!wa_chat", BridgeNetwork::WhatsApp, 0, 1500);
        data.apply_sync_batch(SyncBatch {
            rooms: vec![wa_bot, wa_chat],
            ..Default::default()
        });
        data
    }

    #[test]
    fn orphaned_logout_scan_only_triggers_on_explicit_confirmation() {
        assert!(data_with_whatsapp_bot_message(
            "⚠️ Your message was not bridged: You're not logged in"
        )
        .networks_with_orphaned_logout_chats()
        .is_empty());
        assert!(
            data_with_whatsapp_bot_message("Your logins:\n- alice (Alice) - CONNECTED")
                .networks_with_orphaned_logout_chats()
                .is_empty()
        );
        assert_eq!(
            data_with_whatsapp_bot_message("Successfully logged out")
                .networks_with_orphaned_logout_chats(),
            vec![BridgeNetwork::WhatsApp]
        );
    }

    #[test]
    fn incremental_sync_preserves_bot_room_flag_and_keeps_it_during_logout_cleanup() {
        let mut data = AppData::default();
        let mut ig_bot = sample_room("!ig_bot", BridgeNetwork::Instagram, 0, 1000);
        ig_bot.is_bridge_bot_room = true;
        ig_bot.display_name = "Instagram bridge bot".into();
        let ig_chat = sample_room("!ig_chat", BridgeNetwork::Instagram, 1, 1500);

        data.apply_sync_batch(SyncBatch {
            rooms: vec![ig_bot, ig_chat],
            ..Default::default()
        });

        // Incremental sync delta for the bot room has no member/state events, so
        // parse_sync_response reports is_bridge_bot_room = false and network = Matrix.
        let mut bot_delta = sample_room("!ig_bot", BridgeNetwork::Matrix, 1, 2000);
        bot_delta.display_name = "!ig_bot".into();
        bot_delta.last_message = "Successfully logged out.".into();
        bot_delta.is_bridge_bot_room = false;

        data.apply_sync_batch(SyncBatch {
            rooms: vec![bot_delta],
            ..Default::default()
        });

        let bot_after = data.rooms.get("!ig_bot").expect("bot room must remain");
        assert!(bot_after.is_bridge_bot_room);
        assert_eq!(bot_after.network, BridgeNetwork::Instagram);
        assert_eq!(
            data.networks_with_orphaned_logout_chats(),
            vec![BridgeNetwork::Instagram]
        );

        let (removed, _) = data.clear_network_chats(BridgeNetwork::Instagram);
        assert_eq!(removed, vec!["!ig_chat".to_string()]);
        assert!(data.rooms.contains_key("!ig_bot"));
    }

    #[test]
    fn sync_batch_outcome_skips_redundant_renders() {
        let mut data = AppData::default();
        let r1 = sample_room("!r1", BridgeNetwork::WhatsApp, 0, 1_000);
        let r2 = sample_room("!r2", BridgeNetwork::Telegram, 0, 1_000);

        let initial = data.apply_sync_batch(SyncBatch {
            rooms: vec![r1.clone(), r2.clone()],
            ..Default::default()
        });
        assert!(initial.room_list_changed);
        assert!(!initial.active_chat_changed);

        data.selected_room_id = Some("!r1".to_string());

        // Empty long-poll sync batch should not trigger any UI rebuild.
        let empty = data.apply_sync_batch(SyncBatch::default());
        assert!(!empty.room_list_changed);
        assert!(!empty.active_chat_changed);
        assert!(!empty.active_chat_has_new_messages);

        // Identical room metadata with no changes should not trigger any UI rebuild.
        let noop_room = data.apply_sync_batch(SyncBatch {
            rooms: vec![r1.clone()],
            ..Default::default()
        });
        assert!(!noop_room.room_list_changed);
        assert!(!noop_room.active_chat_changed);

        // Activity in a non-selected room updates room list but not the active chat.
        let mut r2_updated = r2.clone();
        r2_updated.last_message = "Nuovo messaggio".to_string();
        r2_updated.last_timestamp_ms = 2_000;
        r2_updated.unread_count = 1;
        let other_room = data.apply_sync_batch(SyncBatch {
            rooms: vec![r2_updated],
            ..Default::default()
        });
        assert!(other_room.room_list_changed);
        assert!(!other_room.active_chat_changed);
        assert!(!other_room.active_chat_has_new_messages);

        // Typing indicator on the active room updates active chat without scrolling or rebuilding room list.
        let mut typing = HashMap::new();
        typing.insert("!r1".to_string(), vec!["Alice".to_string()]);
        let typing_start = data.apply_sync_batch(SyncBatch {
            typing_users: typing.clone(),
            ..Default::default()
        });
        assert!(!typing_start.room_list_changed);
        assert!(typing_start.active_chat_changed);
        assert!(!typing_start.active_chat_has_new_messages);

        // Repeated identical typing event is a no-op.
        let typing_same = data.apply_sync_batch(SyncBatch {
            typing_users: typing,
            ..Default::default()
        });
        assert!(!typing_same.room_list_changed);
        assert!(!typing_same.active_chat_changed);

        // New timeline message in the active room marks active_chat_has_new_messages.
        let mut timelines = HashMap::new();
        timelines.insert(
            "!r1".to_string(),
            vec![ChatMessage {
                id: "ev1".to_string(),
                event_id: Some("$ev1".to_string()),
                room_id: "!r1".to_string(),
                sender_id: "@alice:example.com".to_string(),
                sender_name: "Alice".to_string(),
                sender_avatar_url: None,
                body: "Ciao!".to_string(),
                timestamp_ms: 3_000,
                is_own: false,
                kind: confluo_core::MessageKind::Text,
                media_url: None,
                filename: None,
                mime_type: None,
                is_edited: false,
                reply_to_event_id: None,
                reply_to_sender: None,
                reply_to_body: None,
                reactions: Vec::new(),
                send_status: confluo_core::SendStatus::Sent,
                is_read_by_others: false,
                network: Some(BridgeNetwork::WhatsApp),
            }],
        );
        let new_msg = data.apply_sync_batch(SyncBatch {
            timelines,
            ..Default::default()
        });
        assert!(!new_msg.room_list_changed);
        assert!(new_msg.active_chat_changed);
        assert!(new_msg.active_chat_has_new_messages);
    }
}
