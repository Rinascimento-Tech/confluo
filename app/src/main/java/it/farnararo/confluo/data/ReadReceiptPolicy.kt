package it.farnararo.confluo.data

import it.farnararo.confluo.model.ChatMessage
import it.farnararo.confluo.model.SendStatus

object ReadReceiptPolicy {
    private val KNOWN_CONTROL_BOT_LOCALPARTS = setOf(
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
    )

    fun isControlBotUserId(userId: String): Boolean {
        val localpart = userId.removePrefix("@").substringBefore(':').lowercase()
        if (localpart.isEmpty()) return false
        return localpart in KNOWN_CONTROL_BOT_LOCALPARTS || localpart.endsWith("bot")
    }

    fun isExternalReader(
        userId: String,
        selfUserId: String?,
        ownGhostIds: Set<String> = emptySet(),
    ): Boolean {
        if (userId.isBlank()) return false
        if (selfUserId != null && userId == selfUserId) return false
        if (userId in ownGhostIds) return false
        if (isControlBotUserId(userId)) return false
        return true
    }

    /**
     * Propagates read status backward within each room independently so merged chats
     * never leak read status from one network's room into another.
     */
    fun propagateReadReceipts(
        messages: List<ChatMessage>,
        extraReadEventIdsByRoom: Map<String, Set<String>> = emptyMap(),
    ): List<ChatMessage> {
        if (messages.isEmpty()) return messages

        val latestReadIndexByRoom = HashMap<String, Int>()
        messages.forEachIndexed { index, msg ->
            val roomReceipts = extraReadEventIdsByRoom[msg.roomId].orEmpty()
            val hasDirectReceipt = msg.isReadByOthers ||
                (msg.eventId != null && msg.eventId in roomReceipts)
            if (hasDirectReceipt) {
                latestReadIndexByRoom[msg.roomId] = index
            }
        }

        if (latestReadIndexByRoom.isEmpty()) return messages

        var changed = false
        val updated = messages.mapIndexed { index, msg ->
            val watermark = latestReadIndexByRoom[msg.roomId]
            val shouldBeRead = msg.isOwn &&
                msg.sendStatus == SendStatus.SENT &&
                watermark != null &&
                index <= watermark
            if (shouldBeRead && !msg.isReadByOthers) {
                changed = true
                msg.copy(isReadByOthers = true)
            } else {
                msg
            }
        }
        return if (changed) updated else messages
    }
}
