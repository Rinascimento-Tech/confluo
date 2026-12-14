package it.farnararo.confluo.data

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test
import org.matrix.rustcomponents.sdk.NoHandle
import org.matrix.rustcomponents.sdk.Room
import org.matrix.rustcomponents.sdk.TaskHandle
import org.matrix.rustcomponents.sdk.Timeline
import org.matrix.rustcomponents.sdk.TimelineDiff
import org.matrix.rustcomponents.sdk.TimelineListener

class TimelineSessionTest {

    private val calls = mutableListOf<String>()

    private val noOpListener = object : TimelineListener {
        override fun onUpdate(diff: List<TimelineDiff>) = Unit
    }

    private inner class FakeHandle : TaskHandle(NoHandle) {
        override fun cancel() {
            calls += "handle.cancel"
        }

        override fun destroy() {
            calls += "handle.destroy"
        }
    }

    private inner class FakeTimeline(private val listenerFailure: Exception? = null) : Timeline(NoHandle) {
        override suspend fun addListener(listener: TimelineListener): TaskHandle {
            listenerFailure?.let { throw it }
            return FakeHandle()
        }

        override fun destroy() {
            calls += "timeline.destroy"
        }
    }

    private inner class FakeRoom(private val createTimeline: () -> Timeline) : Room(NoHandle) {
        override suspend fun timeline(): Timeline = createTimeline()

        override fun destroy() {
            calls += "room.destroy"
        }
    }

    private val expectedCloseCalls = listOf("handle.cancel", "handle.destroy", "timeline.destroy", "room.destroy")

    @Test
    fun closeCancelsAndDestroysAllHandles() {
        val session = TimelineSession(room = FakeRoom { FakeTimeline() }, timeline = FakeTimeline(), handle = FakeHandle())

        session.close()

        assertEquals(expectedCloseCalls, calls)
    }

    @Test
    fun secondCloseIsNoOp() {
        val session = TimelineSession(room = FakeRoom { FakeTimeline() }, timeline = FakeTimeline(), handle = FakeHandle())

        session.close()
        session.close()

        assertEquals(expectedCloseCalls, calls)
    }

    @Test
    fun openTimelineSessionOwnsTheGivenRoom() = runTest {
        val timeline = FakeTimeline()
        val room = FakeRoom { timeline }

        val session = openTimelineSession(room, noOpListener)

        assertSame(room, session.room)
        assertSame(timeline, session.timeline)
        assertEquals(emptyList<String>(), calls)
    }

    @Test
    fun openTimelineSessionDestroysRoomWhenTimelineFails() = runTest {
        val failure = IllegalStateException("timeline unavailable")
        val room = FakeRoom { throw failure }

        val thrown = runCatching { openTimelineSession(room, noOpListener) }.exceptionOrNull()

        assertSame(failure, thrown)
        assertEquals(listOf("room.destroy"), calls)
    }

    @Test
    fun openTimelineSessionDestroysTimelineAndRoomWhenListenerFails() = runTest {
        val failure = IllegalStateException("listener rejected")
        val room = FakeRoom { FakeTimeline(listenerFailure = failure) }

        val thrown = runCatching { openTimelineSession(room, noOpListener) }.exceptionOrNull()

        assertSame(failure, thrown)
        assertEquals(listOf("timeline.destroy", "room.destroy"), calls)
    }
}
