package it.farnararo.confluo.data

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.MutablePreferences
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import it.farnararo.confluo.model.AutoArchiveRule
import it.farnararo.confluo.model.BookmarkedMessage
import it.farnararo.confluo.model.ChatReminder
import it.farnararo.confluo.model.RoomDraft
import it.farnararo.confluo.model.ScheduledMessage
import it.farnararo.confluo.widget.WidgetSnapshot
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import org.matrix.rustcomponents.sdk.Session
import org.matrix.rustcomponents.sdk.SlidingSyncVersion

private val Context.dataStore: DataStore<Preferences> by preferencesDataStore(name = "confluo_session")

data class PushSettings(
    val enabled: Boolean = false,
    /** Gateway push Matrix (Sygnal) scelto a mano; vuoto = default di build. */
    val gatewayUrl: String = "",
    /** Token FCM attuale (vuoto se non ancora registrato). */
    val endpoint: String = "",
    /** Gateway con cui il pusher è registrato sul homeserver. */
    val registeredGateway: String = "",
    val pollingIntervalMinutes: Int = 15,
)

enum class ThemeMode(val label: String) {
    SYSTEM("Sistema"),
    LIGHT("Chiaro"),
    DARK("Scuro"),
}

enum class AppLockTimeout(val label: String, val millis: Long) {
    IMMEDIATE("Immediato", 0L),
    ONE_MINUTE("1 minuto", 60_000L),
    FIVE_MINUTES("5 minuti", 300_000L),
}

data class AppLockSettings(
    val enabled: Boolean = false,
    val timeout: AppLockTimeout = AppLockTimeout.IMMEDIATE,
)

object AppLockPolicy {
    fun shouldLock(
        enabled: Boolean,
        timeout: AppLockTimeout,
        lastBackgroundAtMs: Long,
        nowMs: Long,
    ): Boolean {
        if (!enabled) return false
        if (lastBackgroundAtMs <= 0L) return true
        return (nowMs - lastBackgroundAtMs).coerceAtLeast(0L) >= timeout.millis
    }
}

data class IncognitoSettings(
    val globalEnabled: Boolean = false,
    val incognitoRoomIds: Set<String> = emptySet(),
)

object IncognitoPolicy {
    fun isIncognito(
        settings: IncognitoSettings,
        roomId: String,
        memberRoomIds: Collection<String> = emptyList(),
    ): Boolean {
        if (settings.globalEnabled) return true
        if (roomId in settings.incognitoRoomIds) return true
        return memberRoomIds.any { it in settings.incognitoRoomIds }
    }

    fun shouldSendAutoReadReceipt(
        settings: IncognitoSettings,
        roomId: String,
        memberRoomIds: Collection<String> = emptyList(),
    ): Boolean = !isIncognito(settings, roomId, memberRoomIds)

    fun shouldSendTyping(
        settings: IncognitoSettings,
        roomId: String,
        memberRoomIds: Collection<String> = emptyList(),
    ): Boolean = !isIncognito(settings, roomId, memberRoomIds)
}

class SessionStore(
    private val context: Context,
    private val secretCipher: SecretCipher = AndroidKeyStoreSecretCipher(),
) {

    companion object {
        private val KEY_ACCESS_TOKEN = stringPreferencesKey("access_token")
        private val KEY_REFRESH_TOKEN = stringPreferencesKey("refresh_token")
        private val KEY_STORE_PASSPHRASE = stringPreferencesKey("store_passphrase")
        private val KEY_USER_ID = stringPreferencesKey("user_id")
        private val KEY_DEVICE_ID = stringPreferencesKey("device_id")
        private val KEY_HOMESERVER_URL = stringPreferencesKey("homeserver_url")
        private val KEY_OAUTH_DATA = stringPreferencesKey("oauth_data")
        private val KEY_SLIDING_SYNC_VERSION = stringPreferencesKey("sliding_sync_version")
        private val KEY_PUSH_ENABLED = booleanPreferencesKey("push_enabled")
        // Chiave storica: prima conteneva l'"endpoint ntfy", ora il gateway push Matrix.
        private val KEY_GATEWAY_URL = stringPreferencesKey("ntfy_url")
        private val KEY_UP_ENDPOINT = stringPreferencesKey("unifiedpush_endpoint")
        private val KEY_REGISTERED_GATEWAY = stringPreferencesKey("pusher_gateway")
        private val KEY_LAST_NOTIFIED_EVENT = stringPreferencesKey("last_notified_event")
        private val KEY_DISCONNECTED_BRIDGES = stringSetPreferencesKey("disconnected_bridges")
        private val KEY_MERGED_CHATS_JSON = stringPreferencesKey("merged_chats_json")
        private val KEY_ONBOARDING_COMPLETED = booleanPreferencesKey("onboarding_completed")
        private val KEY_APP_LOCK_ENABLED = booleanPreferencesKey("app_lock_enabled")
        private val KEY_APP_LOCK_TIMEOUT = stringPreferencesKey("app_lock_timeout")
        private val KEY_ROOM_DRAFTS_JSON = stringPreferencesKey("room_drafts_json")
        private val KEY_BOOKMARKS_JSON = stringPreferencesKey("bookmarks_json")
        private val KEY_AUTO_ARCHIVE_RULE = stringPreferencesKey("auto_archive_rule")
        private val KEY_THEME_MODE = stringPreferencesKey("theme_mode")
        private val KEY_PHOTO_SEND_QUALITY = stringPreferencesKey("photo_send_quality")
        private val KEY_SCHEDULED_MESSAGES_JSON = stringPreferencesKey("scheduled_messages_json")
        private val KEY_REMINDERS_JSON = stringPreferencesKey("reminders_json")
        private val KEY_WIDGET_SNAPSHOT_JSON = stringPreferencesKey("widget_snapshot_json")
        private val KEY_STT_AUTO_TRANSCRIBE = booleanPreferencesKey("stt_auto_transcribe")
        private val KEY_STT_BASE_URL = stringPreferencesKey("stt_base_url")
        private val KEY_INCOGNITO_GLOBAL = booleanPreferencesKey("incognito_global")
        private val KEY_INCOGNITO_ROOM_IDS = stringSetPreferencesKey("incognito_room_ids")
        private val jsonCodec = Json { ignoreUnknownKeys = true }
    }

    val scheduledMessagesFlow: Flow<List<ScheduledMessage>> = context.dataStore.data.map { prefs ->
        val raw = prefs[KEY_SCHEDULED_MESSAGES_JSON] ?: return@map emptyList()
        runCatching {
            jsonCodec.decodeFromString(ListSerializer(ScheduledMessage.serializer()), raw)
        }.getOrDefault(emptyList())
    }

    val remindersFlow: Flow<List<ChatReminder>> = context.dataStore.data.map { prefs ->
        val raw = prefs[KEY_REMINDERS_JSON] ?: return@map emptyList()
        runCatching {
            jsonCodec.decodeFromString(ListSerializer(ChatReminder.serializer()), raw)
        }.getOrDefault(emptyList())
    }

    val roomDraftsFlow: Flow<Map<String, RoomDraft>> = context.dataStore.data.map { prefs ->
        val raw = prefs[KEY_ROOM_DRAFTS_JSON] ?: return@map emptyMap()
        runCatching {
            jsonCodec.decodeFromString(
                MapSerializer(String.serializer(), RoomDraft.serializer()),
                raw,
            )
        }.getOrDefault(emptyMap())
    }

    val bookmarksFlow: Flow<List<BookmarkedMessage>> = context.dataStore.data.map { prefs ->
        val raw = prefs[KEY_BOOKMARKS_JSON] ?: return@map emptyList()
        runCatching {
            jsonCodec.decodeFromString(ListSerializer(BookmarkedMessage.serializer()), raw)
        }.getOrDefault(emptyList())
    }

    val autoArchiveRuleFlow: Flow<AutoArchiveRule> = context.dataStore.data.map { prefs ->
        prefs[KEY_AUTO_ARCHIVE_RULE]?.let { raw ->
            runCatching { AutoArchiveRule.valueOf(raw) }.getOrNull()
        } ?: AutoArchiveRule.OFF
    }

    val themeModeFlow: Flow<ThemeMode> = context.dataStore.data.map { prefs ->
        prefs[KEY_THEME_MODE]?.let { raw ->
            runCatching { ThemeMode.valueOf(raw) }.getOrNull()
        } ?: ThemeMode.SYSTEM
    }

    val photoSendQualityFlow: Flow<PhotoSendQuality> = context.dataStore.data.map { prefs ->
        photoSendQualityFromStored(prefs[KEY_PHOTO_SEND_QUALITY])
    }

    val appLockSettingsFlow: Flow<AppLockSettings> = context.dataStore.data.map { prefs ->
        val timeout = prefs[KEY_APP_LOCK_TIMEOUT]?.let { raw ->
            runCatching { AppLockTimeout.valueOf(raw) }.getOrNull()
        } ?: AppLockTimeout.IMMEDIATE
        AppLockSettings(
            enabled = prefs[KEY_APP_LOCK_ENABLED] ?: false,
            timeout = timeout,
        )
    }

    val pushSettingsFlow: Flow<PushSettings> = context.dataStore.data.map { prefs ->
        PushSettings(
            enabled = prefs[KEY_PUSH_ENABLED] ?: false,
            gatewayUrl = prefs[KEY_GATEWAY_URL] ?: "",
            endpoint = prefs[KEY_UP_ENDPOINT] ?: "",
            registeredGateway = prefs[KEY_REGISTERED_GATEWAY] ?: "",
        )
    }

    suspend fun saveSession(session: Session) {
        val encryptedAccessToken = secretCipher.encrypt(session.accessToken)
        val encryptedRefreshToken = session.refreshToken?.let { secretCipher.encrypt(it) }
        val encryptedOauthData = session.oauthData?.let { secretCipher.encrypt(it) }
        context.dataStore.edit { prefs ->
            prefs[KEY_ACCESS_TOKEN] = encryptedAccessToken
            if (encryptedRefreshToken != null) {
                prefs[KEY_REFRESH_TOKEN] = encryptedRefreshToken
            } else {
                prefs.remove(KEY_REFRESH_TOKEN)
            }
            prefs[KEY_USER_ID] = session.userId
            prefs[KEY_DEVICE_ID] = session.deviceId
            prefs[KEY_HOMESERVER_URL] = session.homeserverUrl
            if (encryptedOauthData != null) {
                prefs[KEY_OAUTH_DATA] = encryptedOauthData
            } else {
                prefs.remove(KEY_OAUTH_DATA)
            }
            prefs[KEY_SLIDING_SYNC_VERSION] = session.slidingSyncVersion.name
        }
    }

    suspend fun loadSession(): Session? {
        val prefs = context.dataStore.data.first()
        val rawAccessToken = prefs[KEY_ACCESS_TOKEN] ?: return null
        val userId = prefs[KEY_USER_ID] ?: return null
        val deviceId = prefs[KEY_DEVICE_ID] ?: return null
        val homeserverUrl = prefs[KEY_HOMESERVER_URL] ?: return null
        val slidingSyncVersion = prefs[KEY_SLIDING_SYNC_VERSION]?.let {
            runCatching { SlidingSyncVersion.valueOf(it) }.getOrNull()
        } ?: SlidingSyncVersion.STABLE

        val decryptedAccess = runCatching { secretCipher.decrypt(rawAccessToken) }.getOrNull() ?: return null
        val rawRefresh = prefs[KEY_REFRESH_TOKEN]
        val decryptedRefresh = if (rawRefresh != null) {
            runCatching { secretCipher.decrypt(rawRefresh) }.getOrNull() ?: return null
        } else {
            null
        }
        val rawOauth = prefs[KEY_OAUTH_DATA]
        val decryptedOauth = if (rawOauth != null) {
            runCatching { secretCipher.decrypt(rawOauth) }.getOrNull() ?: return null
        } else {
            null
        }

        val session = Session(
            accessToken = decryptedAccess.value,
            refreshToken = decryptedRefresh?.value,
            userId = userId,
            deviceId = deviceId,
            homeserverUrl = homeserverUrl,
            oauthData = decryptedOauth?.value,
            slidingSyncVersion = slidingSyncVersion,
        )
        if (decryptedAccess.needsMigration ||
            decryptedRefresh?.needsMigration == true ||
            decryptedOauth?.needsMigration == true
        ) {
            runCatching { saveSession(session) }
        }
        return session
    }

    suspend fun loadStorePassphrase(): String? {
        val raw = context.dataStore.data.first()[KEY_STORE_PASSPHRASE] ?: return null
        val decrypted = runCatching { secretCipher.decrypt(raw) }.getOrNull() ?: return null
        if (decrypted.needsMigration) {
            val reencrypted = secretCipher.encrypt(decrypted.value)
            context.dataStore.edit { prefs -> prefs[KEY_STORE_PASSPHRASE] = reencrypted }
        }
        return decrypted.value
    }

    suspend fun getOrCreateStorePassphrase(): String {
        loadStorePassphrase()?.let { return it }
        return rotateStorePassphrase()
    }

    suspend fun rotateStorePassphrase(): String {
        val passphrase = AesGcmSecretCipher.generatePassphrase()
        val encrypted = secretCipher.encrypt(passphrase)
        context.dataStore.edit { prefs ->
            prefs[KEY_STORE_PASSPHRASE] = encrypted
        }
        return passphrase
    }

    suspend fun clearCredentials() {
        context.dataStore.edit { prefs -> prefs.removeCredentials() }
    }

    private fun MutablePreferences.removeCredentials() {
        remove(KEY_ACCESS_TOKEN)
        remove(KEY_REFRESH_TOKEN)
        remove(KEY_STORE_PASSPHRASE)
        remove(KEY_USER_ID)
        remove(KEY_DEVICE_ID)
        remove(KEY_HOMESERVER_URL)
        remove(KEY_OAUTH_DATA)
        remove(KEY_SLIDING_SYNC_VERSION)
    }

    suspend fun clearSession() {
        context.dataStore.edit { prefs ->
            prefs.removeCredentials()
            prefs.remove(KEY_DISCONNECTED_BRIDGES)
            prefs.remove(KEY_MERGED_CHATS_JSON)
            prefs.remove(KEY_ONBOARDING_COMPLETED)
            prefs.remove(KEY_APP_LOCK_ENABLED)
            prefs.remove(KEY_APP_LOCK_TIMEOUT)
            prefs.remove(KEY_ROOM_DRAFTS_JSON)
            prefs.remove(KEY_BOOKMARKS_JSON)
            prefs.remove(KEY_AUTO_ARCHIVE_RULE)
            prefs.remove(KEY_SCHEDULED_MESSAGES_JSON)
            prefs.remove(KEY_REMINDERS_JSON)
            prefs.remove(KEY_WIDGET_SNAPSHOT_JSON)
            prefs.remove(KEY_LAST_NOTIFIED_EVENT)
            prefs.remove(KEY_INCOGNITO_GLOBAL)
            prefs.remove(KEY_INCOGNITO_ROOM_IDS)
        }
    }

    suspend fun pushSettings(): PushSettings = pushSettingsFlow.first()

    suspend fun updatePushSettings(enabled: Boolean, gatewayUrl: String) {
        context.dataStore.edit { prefs ->
            prefs[KEY_PUSH_ENABLED] = enabled
            prefs[KEY_GATEWAY_URL] = gatewayUrl.trim()
        }
    }

    suspend fun setPushEndpoint(endpoint: String?) {
        context.dataStore.edit { prefs ->
            if (endpoint.isNullOrBlank()) prefs.remove(KEY_UP_ENDPOINT) else prefs[KEY_UP_ENDPOINT] = endpoint
        }
    }

    suspend fun setRegisteredGateway(gateway: String?) {
        context.dataStore.edit { prefs ->
            if (gateway.isNullOrBlank()) {
                prefs.remove(KEY_REGISTERED_GATEWAY)
            } else {
                prefs[KEY_REGISTERED_GATEWAY] = gateway
            }
        }
    }

    suspend fun getLastNotifiedEventId(): String? =
        context.dataStore.data.first()[KEY_LAST_NOTIFIED_EVENT]

    suspend fun setLastNotifiedEventId(eventId: String) {
        context.dataStore.edit { prefs ->
            prefs[KEY_LAST_NOTIFIED_EVENT] = eventId
        }
    }

    suspend fun loadDisconnectedBridges(): Set<String> =
        context.dataStore.data.first()[KEY_DISCONNECTED_BRIDGES] ?: emptySet()

    suspend fun setBridgeDisconnected(networkName: String, disconnected: Boolean) {
        context.dataStore.edit { prefs ->
            val current = prefs[KEY_DISCONNECTED_BRIDGES] ?: emptySet()
            val updated = if (disconnected) current + networkName else current - networkName
            if (updated.isEmpty()) {
                prefs.remove(KEY_DISCONNECTED_BRIDGES)
            } else {
                prefs[KEY_DISCONNECTED_BRIDGES] = updated
            }
        }
    }

    suspend fun loadMergedChatsJson(): String? =
        context.dataStore.data.first()[KEY_MERGED_CHATS_JSON]

    suspend fun saveMergedChatsJson(json: String?) {
        context.dataStore.edit { prefs ->
            if (json.isNullOrBlank()) {
                prefs.remove(KEY_MERGED_CHATS_JSON)
            } else {
                prefs[KEY_MERGED_CHATS_JSON] = json
            }
        }
    }

    suspend fun isOnboardingCompleted(): Boolean =
        context.dataStore.data.first()[KEY_ONBOARDING_COMPLETED] ?: false

    suspend fun setOnboardingCompleted(completed: Boolean) {
        context.dataStore.edit { prefs ->
            prefs[KEY_ONBOARDING_COMPLETED] = completed
        }
    }

    suspend fun isAppLockEnabled(): Boolean =
        context.dataStore.data.first()[KEY_APP_LOCK_ENABLED] ?: false

    suspend fun setAppLockEnabled(enabled: Boolean) {
        context.dataStore.edit { prefs ->
            prefs[KEY_APP_LOCK_ENABLED] = enabled
        }
    }

    suspend fun setThemeMode(mode: ThemeMode) {
        context.dataStore.edit { prefs ->
            prefs[KEY_THEME_MODE] = mode.name
        }
    }

    suspend fun setPhotoSendQuality(quality: PhotoSendQuality) {
        context.dataStore.edit { prefs ->
            prefs[KEY_PHOTO_SEND_QUALITY] = quality.name
        }
    }

    suspend fun setAppLockTimeout(timeout: AppLockTimeout) {
        context.dataStore.edit { prefs ->
            prefs[KEY_APP_LOCK_TIMEOUT] = timeout.name
        }
    }

    suspend fun saveRoomDraft(roomId: String, draft: RoomDraft?) {
        context.dataStore.edit { prefs ->
            val current = prefs[KEY_ROOM_DRAFTS_JSON]?.let { raw ->
                runCatching {
                    jsonCodec.decodeFromString(
                        MapSerializer(String.serializer(), RoomDraft.serializer()),
                        raw,
                    )
                }.getOrNull()
            }?.toMutableMap() ?: mutableMapOf()
            if (draft == null || (draft.text.isBlank() && draft.replyToEventId == null)) {
                current.remove(roomId)
            } else {
                current[roomId] = draft
            }
            if (current.isEmpty()) {
                prefs.remove(KEY_ROOM_DRAFTS_JSON)
            } else {
                prefs[KEY_ROOM_DRAFTS_JSON] = jsonCodec.encodeToString(
                    MapSerializer(String.serializer(), RoomDraft.serializer()),
                    current,
                )
            }
        }
    }

    suspend fun saveBookmarks(bookmarks: List<BookmarkedMessage>) {
        context.dataStore.edit { prefs ->
            if (bookmarks.isEmpty()) {
                prefs.remove(KEY_BOOKMARKS_JSON)
            } else {
                prefs[KEY_BOOKMARKS_JSON] = jsonCodec.encodeToString(
                    ListSerializer(BookmarkedMessage.serializer()),
                    bookmarks,
                )
            }
        }
    }

    suspend fun setAutoArchiveRule(rule: AutoArchiveRule) {
        context.dataStore.edit { prefs ->
            prefs[KEY_AUTO_ARCHIVE_RULE] = rule.name
        }
    }

    suspend fun loadScheduledMessages(): List<ScheduledMessage> = scheduledMessagesFlow.first()

    suspend fun saveScheduledMessages(items: List<ScheduledMessage>) {
        context.dataStore.edit { prefs ->
            if (items.isEmpty()) {
                prefs.remove(KEY_SCHEDULED_MESSAGES_JSON)
            } else {
                prefs[KEY_SCHEDULED_MESSAGES_JSON] = jsonCodec.encodeToString(
                    ListSerializer(ScheduledMessage.serializer()),
                    items,
                )
            }
        }
    }

    suspend fun loadReminders(): List<ChatReminder> = remindersFlow.first()

    suspend fun saveReminders(items: List<ChatReminder>) {
        context.dataStore.edit { prefs ->
            if (items.isEmpty()) {
                prefs.remove(KEY_REMINDERS_JSON)
            } else {
                prefs[KEY_REMINDERS_JSON] = jsonCodec.encodeToString(
                    ListSerializer(ChatReminder.serializer()),
                    items,
                )
            }
        }
    }

    val widgetSnapshotFlow: Flow<WidgetSnapshot> = context.dataStore.data.map { prefs ->
        val raw = prefs[KEY_WIDGET_SNAPSHOT_JSON] ?: return@map WidgetSnapshot()
        runCatching {
            jsonCodec.decodeFromString(WidgetSnapshot.serializer(), raw)
        }.getOrDefault(WidgetSnapshot())
    }

    suspend fun loadWidgetSnapshot(): WidgetSnapshot {
        val raw = context.dataStore.data.first()[KEY_WIDGET_SNAPSHOT_JSON] ?: return WidgetSnapshot()
        return runCatching {
            jsonCodec.decodeFromString(WidgetSnapshot.serializer(), raw)
        }.getOrDefault(WidgetSnapshot())
    }

    suspend fun saveWidgetSnapshot(snapshot: WidgetSnapshot) {
        context.dataStore.edit { prefs ->
            prefs[KEY_WIDGET_SNAPSHOT_JSON] = jsonCodec.encodeToString(WidgetSnapshot.serializer(), snapshot)
        }
    }

    val sttSettingsFlow: Flow<SttSettings> = context.dataStore.data.map { prefs ->
        SttSettings(
            autoTranscribe = prefs[KEY_STT_AUTO_TRANSCRIBE] ?: false,
            baseUrl = prefs[KEY_STT_BASE_URL].orEmpty(),
        )
    }

    suspend fun saveSttSettings(autoTranscribe: Boolean, baseUrl: String) {
        context.dataStore.edit { prefs ->
            prefs[KEY_STT_AUTO_TRANSCRIBE] = autoTranscribe
            val trimmed = baseUrl.trim()
            if (trimmed.isEmpty()) {
                prefs.remove(KEY_STT_BASE_URL)
            } else {
                prefs[KEY_STT_BASE_URL] = trimmed
            }
        }
    }

    val incognitoSettingsFlow: Flow<IncognitoSettings> = context.dataStore.data.map { prefs ->
        IncognitoSettings(
            globalEnabled = prefs[KEY_INCOGNITO_GLOBAL] ?: false,
            incognitoRoomIds = prefs[KEY_INCOGNITO_ROOM_IDS] ?: emptySet(),
        )
    }

    suspend fun setGlobalIncognito(enabled: Boolean) {
        context.dataStore.edit { prefs ->
            prefs[KEY_INCOGNITO_GLOBAL] = enabled
        }
    }

    suspend fun setRoomsIncognito(roomIds: Collection<String>, enabled: Boolean) {
        if (roomIds.isEmpty()) return
        context.dataStore.edit { prefs ->
            val current = prefs[KEY_INCOGNITO_ROOM_IDS] ?: emptySet()
            val updated = if (enabled) current + roomIds else current - roomIds.toSet()
            if (updated.isEmpty()) {
                prefs.remove(KEY_INCOGNITO_ROOM_IDS)
            } else {
                prefs[KEY_INCOGNITO_ROOM_IDS] = updated
            }
        }
    }
}
