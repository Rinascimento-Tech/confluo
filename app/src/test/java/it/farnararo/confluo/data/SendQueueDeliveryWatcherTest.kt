package it.farnararo.confluo.data

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.matrix.rustcomponents.sdk.QueueWedgeError
import org.matrix.rustcomponents.sdk.RoomSendQueueUpdate

class SendQueueDeliveryWatcherTest {

    private fun watcherTracking(transactionId: String) = SendQueueDeliveryWatcher().apply {
        onUpdate(RoomSendQueueUpdate.NewLocalEvent(transactionId))
    }

    @Test
    fun confirmsDeliveryWhenOwnEventIsSent() = runTest {
        val watcher = watcherTracking("own")

        watcher.onUpdate(RoomSendQueueUpdate.SentEvent("own", "\$event"))

        assertTrue(watcher.awaitDelivery(TIMEOUT_MS))
    }

    @Test
    fun reportsFailureWhenOwnEventFailsToSend() = runTest {
        val watcher = watcherTracking("own")

        watcher.onUpdate(
            RoomSendQueueUpdate.SendError(
                transactionId = "own",
                error = QueueWedgeError.GenericApiError("server error"),
                isRecoverable = false,
            ),
        )

        assertFalse(watcher.awaitDelivery(TIMEOUT_MS))
    }

    @Test
    fun reportsFailureWhenOwnEventIsCancelled() = runTest {
        val watcher = watcherTracking("own")

        watcher.onUpdate(RoomSendQueueUpdate.CancelledLocalEvent("own"))

        assertFalse(watcher.awaitDelivery(TIMEOUT_MS))
    }

    @Test
    fun ignoresUpdatesOfOtherEventsAndTimesOut() = runTest {
        val watcher = watcherTracking("own")

        watcher.onUpdate(RoomSendQueueUpdate.NewLocalEvent("other"))
        watcher.onUpdate(RoomSendQueueUpdate.SentEvent("other", "\$event"))

        assertFalse(watcher.awaitDelivery(TIMEOUT_MS))
    }

    @Test
    fun ignoresSentEventsBeforeOwnEventIsQueued() = runTest {
        val watcher = SendQueueDeliveryWatcher()

        watcher.onUpdate(RoomSendQueueUpdate.SentEvent("earlier", "\$event"))
        watcher.onUpdate(RoomSendQueueUpdate.NewLocalEvent("own"))

        assertFalse(watcher.awaitDelivery(TIMEOUT_MS))
    }

    private companion object {
        const val TIMEOUT_MS = 1_000L
    }
}
