package it.farnararo.confluo.push

import it.farnararo.confluo.model.BridgeNetwork
import it.farnararo.confluo.model.ChatRoomSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PerRoomNotificationPlanTest {

    private fun room(
        id: String,
        name: String,
        unread: Int,
        ts: Long,
        msg: String = "hello",
    ) = ChatRoomSummary(
        id = id,
        displayName = name,
        network = BridgeNetwork.WHATSAPP,
        unreadCount = unread,
        lastMessage = msg,
        lastTimestampMs = ts,
        isEncrypted = false,
        isDirect = true,
        isPinned = false,
        isLowPriority = false,
        avatarUrl = null,
        isBridgeBotRoom = false,
    )

    @Test
    fun postsSingleRoomNotificationWithoutGroupSummary() {
        val alice = room("!alice:hs", "Alice", unread = 1, ts = 1_000L)
        val plan = resolvePerRoomNotificationPlan(
            unreadRooms = listOf(alice),
            previous = emptyMap(),
            activeRoomIds = emptySet(),
            hasActiveSummary = false,
        )

        assertEquals(listOf(RoomNotificationUpdate(alice, silent = false)), plan.postRooms)
        assertTrue(plan.cancelRoomIds.isEmpty())
        assertEquals(SummaryNotificationAction.NoOp, plan.summary)
    }

    @Test
    fun secondUnreadRoomAlertsOnlyNewRoomAndCreatesSilentGroupSummary() {
        val alice = room("!alice:hs", "Alice", unread = 1, ts = 1_000L)
        val bob = room("!bob:hs", "Bob", unread = 2, ts = 2_000L)
        val plan = resolvePerRoomNotificationPlan(
            unreadRooms = listOf(alice, bob),
            previous = mapOf("!alice:hs" to SeenUnreadState(1, 1_000L)),
            activeRoomIds = setOf("!alice:hs"),
            hasActiveSummary = false,
        )

        assertEquals(listOf(RoomNotificationUpdate(bob, silent = false)), plan.postRooms)
        assertTrue(plan.cancelRoomIds.isEmpty())
        val summary = plan.summary as SummaryNotificationAction.Show
        assertEquals(3, summary.totalUnread)
        assertTrue(summary.silent)
        assertEquals(listOf("!bob:hs", "!alice:hs"), summary.unreadRooms.map { it.id })
    }

    @Test
    fun readingOneOfTwoRoomsCancelsOnlyThatRoomAndSummaryWithoutReAlertingOther() {
        val bob = room("!bob:hs", "Bob", unread = 2, ts = 2_000L)
        val plan = resolvePerRoomNotificationPlan(
            unreadRooms = listOf(bob),
            previous = mapOf(
                "!alice:hs" to SeenUnreadState(1, 1_000L),
                "!bob:hs" to SeenUnreadState(2, 2_000L),
            ),
            activeRoomIds = setOf("!alice:hs", "!bob:hs"),
            hasActiveSummary = true,
            forceSilent = true,
        )

        assertTrue(plan.postRooms.isEmpty())
        assertEquals(setOf("!alice:hs"), plan.cancelRoomIds)
        assertEquals(SummaryNotificationAction.Cancel, plan.summary)
    }

    @Test
    fun readingLastRoomCancelsEverything() {
        val plan = resolvePerRoomNotificationPlan(
            unreadRooms = emptyList(),
            previous = mapOf("!bob:hs" to SeenUnreadState(2, 2_000L)),
            activeRoomIds = setOf("!bob:hs"),
            hasActiveSummary = true,
        )

        assertTrue(plan.postRooms.isEmpty())
        assertEquals(setOf("!bob:hs"), plan.cancelRoomIds)
        assertEquals(SummaryNotificationAction.Cancel, plan.summary)
    }

    @Test
    fun dismissedNotificationsDoNotResurrectOrphanGroupSummary() {
        val alice = room("!alice:hs", "Alice", unread = 1, ts = 1_000L)
        val bob = room("!bob:hs", "Bob", unread = 2, ts = 2_000L)
        val plan = resolvePerRoomNotificationPlan(
            unreadRooms = listOf(alice, bob),
            previous = mapOf(
                "!alice:hs" to SeenUnreadState(1, 1_000L),
                "!bob:hs" to SeenUnreadState(2, 2_000L),
            ),
            activeRoomIds = emptySet(),
            hasActiveSummary = false,
        )

        assertTrue(plan.postRooms.isEmpty())
        assertTrue(plan.cancelRoomIds.isEmpty())
        assertEquals(SummaryNotificationAction.NoOp, plan.summary)
    }

    @Test
    fun roomNotificationIdsStayDisjointFromSummaryRemindersAndFailedScheduledIds() {
        val highestOtherId = 7_000 + 0x0FFF
        listOf("!a:hs", "!room-1:example.org", "!very-long-room-id-123456:matrix.org").forEach { id ->
            val notifId = roomNotificationId(id)
            assertTrue(notifId > highestOtherId)
            assertEquals(notifId, roomNotificationId(id))
            assertFalse(notifId == 1001)
        }
    }
}
