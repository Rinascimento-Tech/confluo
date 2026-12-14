package it.farnararo.confluo.data

import org.matrix.rustcomponents.sdk.Room
import org.matrix.rustcomponents.sdk.TaskHandle
import org.matrix.rustcomponents.sdk.Timeline
import org.matrix.rustcomponents.sdk.TimelineListener
import java.util.concurrent.atomic.AtomicBoolean

class TimelineSession(
    val room: Room,
    val timeline: Timeline,
    private val handle: TaskHandle,
) {
    private val closed = AtomicBoolean(false)

    fun close() {
        if (!closed.compareAndSet(false, true)) return
        handle.cancel()
        handle.destroy()
        timeline.destroy()
        room.destroy()
    }
}

internal suspend fun openTimelineSession(sessionRoom: Room, listener: TimelineListener): TimelineSession {
    var timeline: Timeline? = null
    try {
        timeline = sessionRoom.timeline()
        val handle = timeline.addListener(listener)
        return TimelineSession(room = sessionRoom, timeline = timeline, handle = handle)
    } catch (err: Throwable) {
        timeline?.destroy()
        sessionRoom.destroy()
        throw err
    }
}
