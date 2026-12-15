package it.farnararo.confluo.push

import androidx.work.ExistingWorkPolicy
import it.farnararo.confluo.model.ScheduledMessage
import org.junit.Assert.assertEquals
import org.junit.Test

class ScheduledSendDecisionTest {
    private fun scheduled(id: String) = ScheduledMessage(
        id = id,
        roomId = "!room:hs",
        roomName = "Room",
        text = "hello $id",
        scheduledAtMs = 1_000L,
    )

    @Test
    fun succeedsWhenMessageWasSent() {
        assertEquals(ScheduledSendOutcome.SENT, scheduledSendOutcome(sent = true, runAttemptCount = 0))
    }

    @Test
    fun succeedsWhenSentOnLastAttempt() {
        val lastAttempt = MAX_SCHEDULED_SEND_ATTEMPTS - 1
        assertEquals(ScheduledSendOutcome.SENT, scheduledSendOutcome(sent = true, runAttemptCount = lastAttempt))
    }

    @Test
    fun retriesFailedSendBeforeAttemptCap() {
        (0 until MAX_SCHEDULED_SEND_ATTEMPTS - 1).forEach { attempt ->
            assertEquals(ScheduledSendOutcome.RETRY, scheduledSendOutcome(sent = false, runAttemptCount = attempt))
        }
    }

    @Test
    fun givesUpOnLastAttempt() {
        val lastAttempt = MAX_SCHEDULED_SEND_ATTEMPTS - 1
        assertEquals(ScheduledSendOutcome.GIVE_UP, scheduledSendOutcome(sent = false, runAttemptCount = lastAttempt))
    }

    @Test
    fun givesUpBeyondAttemptCap() {
        assertEquals(
            ScheduledSendOutcome.GIVE_UP,
            scheduledSendOutcome(sent = false, runAttemptCount = MAX_SCHEDULED_SEND_ATTEMPTS + 3),
        )
    }

    @Test
    fun marksOnlyTheGivenScheduledMessageAsFailed() {
        val marked = listOf(scheduled("a"), scheduled("b")).markedFailed("b")
        assertEquals(listOf(false, true), marked.map { it.failed })
        assertEquals(listOf("a", "b"), marked.map { it.id })
    }

    @Test
    fun appStartKeepsPendingWorkAndItsAttemptCount() {
        assertEquals(ExistingWorkPolicy.KEEP, ScheduledWorkTrigger.APP_START.existingWorkPolicy)
    }

    @Test
    fun userChangeReplacesPendingWork() {
        assertEquals(ExistingWorkPolicy.REPLACE, ScheduledWorkTrigger.USER_CHANGE.existingWorkPolicy)
    }

    @Test
    fun leavesListUnchangedWhenScheduledMessageIsMissing() {
        val items = listOf(scheduled("a"))
        assertEquals(items, items.markedFailed("missing"))
    }
}
