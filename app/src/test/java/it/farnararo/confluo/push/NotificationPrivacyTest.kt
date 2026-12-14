package it.farnararo.confluo.push

import androidx.core.app.NotificationCompat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class NotificationPrivacyTest {

    @Test
    fun hidesPreviewAndSenderWhenAppLockEnabled() {
        val content = buildNotificationContent(
            title = "WhatsApp • Alice",
            body = "Secret OTP 123456",
            unreadCount = 1,
            appLockEnabled = true,
        )

        assertEquals("Confluo", content.title)
        assertEquals("Nuovo messaggio", content.body)
        assertEquals("Confluo", content.publicTitle)
        assertEquals("Nuovo messaggio", content.publicBody)
        assertEquals(NotificationCompat.VISIBILITY_PRIVATE, content.visibility)
        assertFalse(content.title.contains("Alice"))
        assertFalse(content.body.contains("123456"))
    }

    @Test
    fun usesGenericPluralCountWhenAppLockEnabledWithMultipleUnread() {
        val content = buildNotificationContent(
            title = "3 nuovi messaggi in 2 chat",
            body = "Private message",
            unreadCount = 3,
            appLockEnabled = true,
        )

        assertEquals("Confluo", content.title)
        assertEquals("3 nuovi messaggi", content.body)
        assertEquals("3 nuovi messaggi", content.publicBody)
        assertEquals(NotificationCompat.VISIBILITY_PRIVATE, content.visibility)
    }

    @Test
    fun hidesReminderPreviewWhenAppLockEnabled() {
        val content = buildNotificationContent(
            title = "Promemoria: Bob",
            body = "Call bank at 10",
            unreadCount = 1,
            appLockEnabled = true,
            isReminder = true,
        )

        assertEquals("Confluo", content.title)
        assertEquals("Nuovo promemoria", content.body)
        assertEquals("Confluo", content.publicTitle)
        assertEquals("Nuovo promemoria", content.publicBody)
        assertEquals(NotificationCompat.VISIBILITY_PRIVATE, content.visibility)
    }

    @Test
    fun preservesPreviewWhenAppLockDisabledWhileKeepingPrivatePublicVersion() {
        val content = buildNotificationContent(
            title = "Telegram • Alice",
            body = "Hello there",
            unreadCount = 1,
            appLockEnabled = false,
        )

        assertEquals("Telegram • Alice", content.title)
        assertEquals("Hello there", content.body)
        assertEquals("Confluo", content.publicTitle)
        assertEquals("Nuovo messaggio", content.publicBody)
        assertEquals(NotificationCompat.VISIBILITY_PRIVATE, content.visibility)
    }
}
