package it.farnararo.confluo.push

import org.junit.Assert.assertTrue
import org.junit.Test

class ScheduledMessageFailureNotificationTest {

    @Test
    fun failedScheduledMessageNotificationIdsStayAboveReminderIds() {
        val highestReminderNotificationId = 2_000 + 0x0FFF
        listOf("a", "schedule-1", "f3c1d2e4-0000-4000-8000-000000000000", "").forEach { scheduleId ->
            assertTrue(failedScheduledMessageNotificationId(scheduleId) > highestReminderNotificationId)
        }
    }
}
