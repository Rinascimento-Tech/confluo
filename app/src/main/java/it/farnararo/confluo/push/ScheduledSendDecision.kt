package it.farnararo.confluo.push

import androidx.work.ExistingWorkPolicy
import it.farnararo.confluo.model.ScheduledMessage

internal const val MAX_SCHEDULED_SEND_ATTEMPTS = 5

enum class ScheduledWorkTrigger(internal val existingWorkPolicy: ExistingWorkPolicy) {
    APP_START(ExistingWorkPolicy.KEEP),
    USER_CHANGE(ExistingWorkPolicy.REPLACE),
}

internal enum class ScheduledSendOutcome { SENT, RETRY, GIVE_UP }

internal fun scheduledSendOutcome(sent: Boolean, runAttemptCount: Int): ScheduledSendOutcome = when {
    sent -> ScheduledSendOutcome.SENT
    runAttemptCount + 1 < MAX_SCHEDULED_SEND_ATTEMPTS -> ScheduledSendOutcome.RETRY
    else -> ScheduledSendOutcome.GIVE_UP
}

internal fun List<ScheduledMessage>.markedFailed(scheduleId: String): List<ScheduledMessage> =
    map { if (it.id == scheduleId) it.copy(failed = true) else it }
