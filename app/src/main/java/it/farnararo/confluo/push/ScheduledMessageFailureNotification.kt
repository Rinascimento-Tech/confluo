package it.farnararo.confluo.push

import android.content.Context
import it.farnararo.confluo.model.ScheduledMessage

private const val FAILED_SCHEDULED_MESSAGE_NOTIFICATION_BASE_ID = 7_000

internal fun failedScheduledMessageNotificationId(scheduleId: String): Int =
    FAILED_SCHEDULED_MESSAGE_NOTIFICATION_BASE_ID + (scheduleId.hashCode() and 0x0FFF)

internal fun showScheduledMessageFailedNotification(
    context: Context,
    item: ScheduledMessage,
    appLockEnabled: Boolean = false,
) {
    NotificationHelper.createChannel(context)
    NotificationHelper.showMessageNotification(
        context = context,
        notificationId = failedScheduledMessageNotificationId(item.id),
        title = "Messaggio programmato non inviato: ${item.roomName}",
        body = item.text,
        roomId = item.roomId,
        appLockEnabled = appLockEnabled,
    )
}
