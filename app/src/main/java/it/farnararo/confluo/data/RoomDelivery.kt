package it.farnararo.confluo.data

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import org.matrix.rustcomponents.sdk.Room
import org.matrix.rustcomponents.sdk.SendHandle
import org.matrix.rustcomponents.sdk.Timeline

private const val DELIVERY_TIMEOUT_MS = 30_000L

internal fun Room.ensureSendQueueEnabled() {
    if (!isSendQueueEnabled()) enableSendQueue(true)
}

internal suspend fun Room.sendAndConfirmDelivery(send: suspend (Timeline) -> SendHandle): Boolean {
    val watcher = SendQueueDeliveryWatcher()
    val subscription = subscribeToSendQueueUpdates(watcher)
    try {
        return timeline().use { timeline -> send(timeline).use { handle -> handle.confirmOrAbort(watcher) } }
    } finally {
        subscription.cancel()
    }
}

private suspend fun SendHandle.confirmOrAbort(watcher: SendQueueDeliveryWatcher): Boolean {
    val delivered = try {
        watcher.awaitDelivery(DELIVERY_TIMEOUT_MS)
    } catch (cancelled: CancellationException) {
        withContext(NonCancellable) { runCatchingUnlessCancelled { abort(null) } }
        throw cancelled
    }
    return delivered || !abort(null)
}
