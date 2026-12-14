package it.farnararo.confluo

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal class BackgroundSyncTracker(
    private val scope: CoroutineScope,
    private val graceDelayMs: Long,
    private val pauseSyncIf: suspend (shouldPause: () -> Boolean) -> Unit,
    private val resumeSync: suspend () -> Unit,
) {
    private var startedActivities = 0
    private var runningWorkers = 0
    private var pendingPause: Job? = null

    val isInForeground: Boolean
        @Synchronized get() = startedActivities > 0

    private val isIdle: Boolean
        @Synchronized get() = startedActivities == 0 && runningWorkers == 0

    private val isIdleWithoutPendingPause: Boolean
        @Synchronized get() = isIdle && pendingPause?.isActive != true

    @Synchronized
    fun onActivityStarted() {
        if (startedActivities++ > 0) return
        pendingPause?.cancel()
        scope.launch { resumeSync() }
    }

    @Synchronized
    fun onActivityStopped() {
        startedActivities = (startedActivities - 1).coerceAtLeast(0)
        if (startedActivities > 0) return
        pendingPause?.cancel()
        pendingPause = scope.launch {
            delay(graceDelayMs)
            pauseSyncIf { isIdle }
        }
    }

    suspend fun <T> holdSync(block: suspend () -> T): T {
        onWorkerStarted()
        try {
            return block()
        } finally {
            withContext(NonCancellable) {
                onWorkerFinished()
                pauseSyncIf { isIdleWithoutPendingPause }
            }
        }
    }

    @Synchronized
    private fun onWorkerStarted() {
        runningWorkers++
        pendingPause?.cancel()
    }

    @Synchronized
    private fun onWorkerFinished() {
        runningWorkers--
    }
}
