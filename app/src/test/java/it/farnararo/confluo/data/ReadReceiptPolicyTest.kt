package it.farnararo.confluo.data

import it.farnararo.confluo.model.ChatMessage
import it.farnararo.confluo.model.MessageKind
import it.farnararo.confluo.model.SendStatus
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ReadReceiptPolicyTest {

    private fun msg(
        id: String,
        roomId: String = "!roomA:example.com",
        isOwn: Boolean = true,
        sendStatus: SendStatus = SendStatus.SENT,
        isReadByOthers: Boolean = false,
    ) = ChatMessage(
        id = "$roomId:$id",
        eventId = id,
        senderId = if (isOwn) "@me:example.com" else "@alice:example.com",
        senderName = if (isOwn) "Me" else "Alice",
        isOwn = isOwn,
        timestampMs = 1000L,
        body = "hi",
        kind = MessageKind.TEXT,
        sendStatus = sendStatus,
        roomId = roomId,
        isReadByOthers = isReadByOthers,
    )

    @Test
    fun `isExternalReader excludes self, own ghosts, and bridge control bots`() {
        assertFalse(ReadReceiptPolicy.isExternalReader("@me:example.com", "@me:example.com"))
        assertFalse(
            ReadReceiptPolicy.isExternalReader(
                "@whatsapp_me:example.com",
                "@me:example.com",
                ownGhostIds = setOf("@whatsapp_me:example.com"),
            ),
        )
        assertFalse(ReadReceiptPolicy.isExternalReader("@whatsappbot:example.com", "@me:example.com"))
        assertFalse(ReadReceiptPolicy.isExternalReader("@confluo_ai:example.com", "@me:example.com"))
        assertTrue(ReadReceiptPolicy.isExternalReader("@alice:example.com", "@me:example.com"))
        assertTrue(ReadReceiptPolicy.isExternalReader("@whatsapp_393331234567:example.com", "@me:example.com"))
    }

    @Test
    fun `propagateReadReceipts marks earlier own sent messages in same room only`() {
        val list = listOf(
            msg("\$1", roomId = "!a:ex", isOwn = true),
            msg("\$2", roomId = "!b:ex", isOwn = true),
            msg("\$3", roomId = "!a:ex", isOwn = true, isReadByOthers = true),
            msg("\$4", roomId = "!a:ex", isOwn = true),
            msg("\$5", roomId = "!a:ex", isOwn = true, sendStatus = SendStatus.SENDING),
        )

        val result = ReadReceiptPolicy.propagateReadReceipts(list)
        assertTrue(result[0].isReadByOthers)
        assertFalse(result[1].isReadByOthers) // isolated room !b:ex
        assertTrue(result[2].isReadByOthers)
        assertFalse(result[3].isReadByOthers) // after watermark
        assertFalse(result[4].isReadByOthers) // still sending
    }

    @Test
    fun `propagateReadReceipts propagates from peer message watermark`() {
        val list = listOf(
            msg("\$1", roomId = "!a:ex", isOwn = true),
            msg("\$2", roomId = "!a:ex", isOwn = false),
        )
        val result = ReadReceiptPolicy.propagateReadReceipts(
            list,
            extraReadEventIdsByRoom = mapOf("!a:ex" to setOf("\$2")),
        )
        assertTrue(result[0].isReadByOthers)
        assertFalse(result[1].isReadByOthers) // peer message itself is not own
    }
}
