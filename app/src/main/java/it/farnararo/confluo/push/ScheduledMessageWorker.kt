package it.farnararo.confluo.push

import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import it.farnararo.confluo.ConfluoApp
import it.farnararo.confluo.data.MatrixClientManager
import it.farnararo.confluo.model.ScheduledMessage
import java.util.concurrent.TimeUnit

class ScheduledMessageWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        val app = applicationContext as? ConfluoApp ?: return Result.failure()
        val scheduleId = inputData.getString(KEY_SCHEDULE_ID) ?: return Result.failure()
        val pending = app.sessionStore.loadScheduledMessages()
        val item = pending.firstOrNull { it.id == scheduleId && !it.failed } ?: return Result.success()

        val sent = app.backgroundSync.holdSync { sendScheduled(app.matrixManager, item) }
        return when (scheduledSendOutcome(sent, runAttemptCount)) {
            ScheduledSendOutcome.SENT -> {
                val remaining = app.sessionStore.loadScheduledMessages().filterNot { it.id == scheduleId }
                app.sessionStore.saveScheduledMessages(remaining)
                Result.success()
            }
            ScheduledSendOutcome.RETRY -> Result.retry()
            ScheduledSendOutcome.GIVE_UP -> {
                app.sessionStore.saveScheduledMessages(app.sessionStore.loadScheduledMessages().markedFailed(scheduleId))
                val appLockEnabled = app.sessionStore.isAppLockEnabled()
                showScheduledMessageFailedNotification(app, item, appLockEnabled = appLockEnabled)
                Result.failure()
            }
        }
    }

    private suspend fun sendScheduled(manager: MatrixClientManager, item: ScheduledMessage): Boolean {
        val startedSyncHere = if (!manager.isLoggedIn.value) {
            if (!manager.tryRestoreSession()) return false
            true
        } else {
            manager.resumeSyncIfPaused()
        }
        if (startedSyncHere) manager.awaitFreshRooms(FRESH_ROOMS_TIMEOUT_MS)
        return manager.sendTextToRoom(item.roomId, item.text, item.replyToEventId)
    }

    companion object {
        private const val KEY_SCHEDULE_ID = "schedule_id"
        private const val FRESH_ROOMS_TIMEOUT_MS = 20_000L
        private fun uniqueName(id: String) = "confluo_sched_$id"

        fun enqueue(context: Context, scheduleId: String, scheduledAtMs: Long) {
            val delayMs = (scheduledAtMs - System.currentTimeMillis()).coerceAtLeast(0L)
            val req = OneTimeWorkRequestBuilder<ScheduledMessageWorker>()
                .setInitialDelay(delayMs, TimeUnit.MILLISECONDS)
                .setConstraints(
                    Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build(),
                )
                .setInputData(workDataOf(KEY_SCHEDULE_ID to scheduleId))
                .build()
            WorkManager.getInstance(context).enqueueUniqueWork(
                uniqueName(scheduleId),
                ExistingWorkPolicy.REPLACE,
                req,
            )
        }

        fun cancel(context: Context, scheduleId: String) {
            WorkManager.getInstance(context).cancelUniqueWork(uniqueName(scheduleId))
        }
    }
}
