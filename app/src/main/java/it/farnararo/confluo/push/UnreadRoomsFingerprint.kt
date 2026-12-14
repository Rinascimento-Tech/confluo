package it.farnararo.confluo.push

import it.farnararo.confluo.model.ChatRoomSummary

/** Stato non letto di una stanza già notificato all'utente. */
internal data class SeenUnreadState(
    val unreadCount: Int,
    val lastTimestampMs: Long,
)

/** Messaggi non letti da mostrare: una chat segnata come non letta conta almeno 1. */
internal fun effectiveUnread(room: ChatRoomSummary): Int =
    maxOf(room.unreadCount, if (room.isMarkedUnread) 1 else 0)

/** Stanze che meritano una notifica: niente bot dei bridge, niente archiviate, solo non lette. */
internal fun unreadRoomsForNotification(rooms: List<ChatRoomSummary>): List<ChatRoomSummary> =
    rooms.filter { it.isConversation && !it.isLowPriority && effectiveUnread(it) > 0 }

internal fun latestActiveRoom(unreadRooms: List<ChatRoomSummary>): ChatRoomSummary =
    unreadRooms.maxBy { it.lastTimestampMs }

internal fun unreadStateOf(unreadRooms: List<ChatRoomSummary>): Map<String, SeenUnreadState> =
    unreadRooms.associate { it.id to SeenUnreadState(effectiveUnread(it), it.lastTimestampMs) }

/**
 * Stanze con attività nuova rispetto all'ultimo stato notificato: mai viste, con più non letti
 * o con un messaggio più recente. Leggere una chat non rende "nuove" le altre.
 */
internal fun roomsWithNewActivity(
    unreadRooms: List<ChatRoomSummary>,
    previous: Map<String, SeenUnreadState>,
): List<ChatRoomSummary> = unreadRooms.filter { room ->
    val seen = previous[room.id]
    seen == null ||
        room.lastTimestampMs > seen.lastTimestampMs ||
        effectiveUnread(room) > seen.unreadCount
}

/** Azione da eseguire sulla notifica dei messaggi in base allo stato non letto corrente. */
internal sealed interface UnreadNotificationAction {
    data object NoOp : UnreadNotificationAction
    data object Cancel : UnreadNotificationAction
    data class Show(
        val topRoom: ChatRoomSummary,
        val totalUnread: Int,
        val unreadRoomCount: Int,
        val silent: Boolean,
    ) : UnreadNotificationAction
}

internal fun resolveUnreadNotificationAction(
    unreadRooms: List<ChatRoomSummary>,
    previous: Map<String, SeenUnreadState>,
    hasActiveNotification: Boolean,
): UnreadNotificationAction {
    if (unreadRooms.isEmpty()) return UnreadNotificationAction.Cancel
    val fresh = roomsWithNewActivity(unreadRooms, previous)
    val totalUnread = unreadRooms.sumOf { effectiveUnread(it) }
    if (fresh.isNotEmpty()) {
        return UnreadNotificationAction.Show(
            topRoom = latestActiveRoom(fresh),
            totalUnread = totalUnread,
            unreadRoomCount = unreadRooms.size,
            silent = false,
        )
    }
    val current = unreadStateOf(unreadRooms)
    if (hasActiveNotification && current != previous) {
        return UnreadNotificationAction.Show(
            topRoom = latestActiveRoom(unreadRooms),
            totalUnread = totalUnread,
            unreadRoomCount = unreadRooms.size,
            silent = true,
        )
    }
    return UnreadNotificationAction.NoOp
}

/**
 * Aggiorna lo stato visto dopo una lettura senza "bruciare" eventuali attività nuove di altre
 * stanze che devono ancora essere notificate: rimuove le stanze lette e abbassa i conteggi
 * diminuiti, ma non aggiunge né alza stanze non ancora notificate.
 */
internal fun pruneSeenStateAfterRead(
    previous: Map<String, SeenUnreadState>,
    current: Map<String, SeenUnreadState>,
): Map<String, SeenUnreadState> {
    if (current.isEmpty()) return emptyMap()
    val updated = LinkedHashMap<String, SeenUnreadState>(previous.size)
    for ((roomId, seen) in previous) {
        val now = current[roomId] ?: continue
        updated[roomId] = SeenUnreadState(
            unreadCount = minOf(seen.unreadCount, now.unreadCount),
            lastTimestampMs = minOf(seen.lastTimestampMs, now.lastTimestampMs),
        )
    }
    return updated
}

/** Una riga per stanza: `roomId<TAB>unread<TAB>timestamp`, ordinate per ID. */
internal fun encodeSeenUnreadState(state: Map<String, SeenUnreadState>): String =
    state.entries
        .sortedBy { it.key }
        .joinToString("\n") { (id, seen) -> "$id\t${seen.unreadCount}\t${seen.lastTimestampMs}" }

/** Deterministic, collision-resistant notification ID for a single conversation. */
internal fun roomNotificationId(roomId: String): Int = 20_000 + (roomId.hashCode() and 0x7FFF)

internal data class RoomNotificationUpdate(
    val room: ChatRoomSummary,
    val silent: Boolean,
)

internal sealed interface SummaryNotificationAction {
    data object NoOp : SummaryNotificationAction
    data object Cancel : SummaryNotificationAction
    data class Show(
        val unreadRooms: List<ChatRoomSummary>,
        val totalUnread: Int,
        val silent: Boolean,
    ) : SummaryNotificationAction
}

internal data class PerRoomNotificationPlan(
    val postRooms: List<RoomNotificationUpdate>,
    val cancelRoomIds: Set<String>,
    val summary: SummaryNotificationAction,
)

/**
 * Computes per-conversation notification updates and group summary actions so each unread
 * conversation gets its own notification, reading one room cancels only that room, and
 * untouched rooms are never re-alerted.
 */
internal fun resolvePerRoomNotificationPlan(
    unreadRooms: List<ChatRoomSummary>,
    previous: Map<String, SeenUnreadState>,
    activeRoomIds: Set<String>,
    hasActiveSummary: Boolean,
    forceSilent: Boolean = false,
): PerRoomNotificationPlan {
    if (unreadRooms.isEmpty()) {
        return PerRoomNotificationPlan(
            postRooms = emptyList(),
            cancelRoomIds = activeRoomIds,
            summary = if (hasActiveSummary) SummaryNotificationAction.Cancel else SummaryNotificationAction.NoOp,
        )
    }

    val unreadById = unreadRooms.associateBy { it.id }
    val cancelRoomIds = activeRoomIds - unreadById.keys
    val freshIds = if (forceSilent) {
        emptySet()
    } else {
        roomsWithNewActivity(unreadRooms, previous).map { it.id }.toSet()
    }

    val postRooms = mutableListOf<RoomNotificationUpdate>()
    for (room in unreadRooms.sortedBy { it.lastTimestampMs }) {
        val currentState = SeenUnreadState(effectiveUnread(room), room.lastTimestampMs)
        val prevState = previous[room.id]
        when {
            room.id in freshIds -> postRooms.add(RoomNotificationUpdate(room = room, silent = false))
            room.id in activeRoomIds && prevState != currentState -> {
                postRooms.add(RoomNotificationUpdate(room = room, silent = true))
            }
        }
    }

    val resultingActiveRoomIds = (activeRoomIds - cancelRoomIds) + postRooms.map { it.room.id }
    val activeUnreadRooms = unreadRooms
        .filter { it.id in resultingActiveRoomIds }
        .sortedByDescending { it.lastTimestampMs }
    val activeTotalUnread = activeUnreadRooms.sumOf { effectiveUnread(it) }
    val summary = when {
        activeUnreadRooms.size >= 2 && (postRooms.isNotEmpty() || cancelRoomIds.isNotEmpty() || !hasActiveSummary) -> {
            SummaryNotificationAction.Show(
                unreadRooms = activeUnreadRooms,
                totalUnread = activeTotalUnread,
                silent = true,
            )
        }
        activeUnreadRooms.size < 2 && hasActiveSummary -> SummaryNotificationAction.Cancel
        else -> SummaryNotificationAction.NoOp
    }

    return PerRoomNotificationPlan(
        postRooms = postRooms,
        cancelRoomIds = cancelRoomIds,
        summary = summary,
    )
}

/** Righe non valide (es. il vecchio formato a fingerprint unico) vengono ignorate. */
internal fun decodeSeenUnreadState(raw: String?): Map<String, SeenUnreadState> {
    if (raw.isNullOrBlank()) return emptyMap()
    return raw.lineSequence()
        .mapNotNull { line ->
            val parts = line.split('\t')
            if (parts.size != 3 || parts[0].isBlank()) return@mapNotNull null
            val unread = parts[1].toIntOrNull() ?: return@mapNotNull null
            val ts = parts[2].toLongOrNull() ?: return@mapNotNull null
            parts[0] to SeenUnreadState(unread, ts)
        }
        .toMap()
}
