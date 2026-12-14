package it.farnararo.confluo.data

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull
import org.matrix.rustcomponents.sdk.RoomSendQueueUpdate
import org.matrix.rustcomponents.sdk.SendQueueListener

internal class SendQueueDeliveryWatcher : SendQueueListener {
    private val delivered = CompletableDeferred<Boolean>()
    private var transactionId: String? = null

    @Synchronized
    override fun onUpdate(update: RoomSendQueueUpdate) {
        if (transactionId == null && update is RoomSendQueueUpdate.NewLocalEvent) {
            transactionId = update.transactionId
            return
        }
        val outcome = deliveryOutcome(update) ?: return
        delivered.complete(outcome)
    }

    suspend fun awaitDelivery(timeoutMs: Long): Boolean =
        withTimeoutOrNull(timeoutMs) { delivered.await() } ?: false

    private fun deliveryOutcome(update: RoomSendQueueUpdate): Boolean? = when {
        update is RoomSendQueueUpdate.SentEvent && update.transactionId == transactionId -> true
        update is RoomSendQueueUpdate.SendError && update.transactionId == transactionId -> false
        update is RoomSendQueueUpdate.CancelledLocalEvent && update.transactionId == transactionId -> false
        else -> null
    }
}
