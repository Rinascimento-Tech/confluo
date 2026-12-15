package it.farnararo.confluo.data

import org.junit.Assert.assertEquals
import org.junit.Test
import org.matrix.rustcomponents.sdk.NoHandle
import org.matrix.rustcomponents.sdk.Room

class RoomDeliveryTest {

    private class FakeRoom(private var sendQueueEnabled: Boolean) : Room(NoHandle) {
        val enableCalls = mutableListOf<Boolean>()

        override fun isSendQueueEnabled(): Boolean = sendQueueEnabled

        override fun enableSendQueue(enable: Boolean) {
            enableCalls += enable
            sendQueueEnabled = enable
        }
    }

    @Test
    fun reenablesASendQueueDisabledByAFailedSend() {
        val room = FakeRoom(sendQueueEnabled = false)

        room.ensureSendQueueEnabled()

        assertEquals(listOf(true), room.enableCalls)
    }

    @Test
    fun leavesAnEnabledSendQueueUntouched() {
        val room = FakeRoom(sendQueueEnabled = true)

        room.ensureSendQueueEnabled()

        assertEquals(emptyList<Boolean>(), room.enableCalls)
    }
}
