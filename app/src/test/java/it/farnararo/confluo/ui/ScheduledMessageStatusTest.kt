package it.farnararo.confluo.ui

import it.farnararo.confluo.model.ScheduledMessage
import org.junit.Assert.assertEquals
import org.junit.Test

class ScheduledMessageStatusTest {
    private val pending = ScheduledMessage(
        id = "a",
        roomId = "!room:hs",
        roomName = "Room",
        text = "hello",
        scheduledAtMs = 1_000L,
    )

    @Test
    fun labelsPendingScheduledMessageAsScheduled() {
        assertEquals("Programmato · 10:30", scheduledMessageStatus(pending, "10:30"))
    }

    @Test
    fun labelsFailedScheduledMessageAsNotSent() {
        assertEquals("Non inviato · 10:30", scheduledMessageStatus(pending.copy(failed = true), "10:30"))
    }
}
