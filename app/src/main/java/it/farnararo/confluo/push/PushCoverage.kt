package it.farnararo.confluo.push

import java.util.concurrent.atomic.AtomicLong

internal class PushCoverage {
    private val receivedPushes = AtomicLong(0)
    private val coveredPushes = AtomicLong(-1)

    fun onPushReceived() {
        receivedPushes.incrementAndGet()
    }

    fun allPushesCovered(): Boolean = coveredPushes.get() >= receivedPushes.get()

    suspend fun <T> cover(check: suspend () -> T): T {
        val pushesBeforeCheck = receivedPushes.get()
        return check().also { coveredPushes.accumulateAndGet(pushesBeforeCheck, ::maxOf) }
    }
}
