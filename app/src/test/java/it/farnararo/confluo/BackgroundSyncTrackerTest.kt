package it.farnararo.confluo

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BackgroundSyncTrackerTest {

    private var pauses = 0
    private var skippedPauses = 0
    private var resumes = 0

    private fun TestScope.tracker() = BackgroundSyncTracker(
        scope = backgroundScope,
        graceDelayMs = GRACE_MS,
        pauseSyncIf = { shouldPause -> if (shouldPause()) pauses++ else skippedPauses++ },
        resumeSync = { resumes++ },
    )

    @Test
    fun pausesSyncOnlyAfterGraceDelayWhenLastActivityStops() = runTest {
        val tracker = tracker()
        tracker.onActivityStarted()
        tracker.onActivityStopped()

        advanceTimeBy(GRACE_MS - 1)
        assertEquals(0, pauses)

        advanceTimeBy(2)
        assertEquals(1, pauses)
        assertFalse(tracker.isInForeground)
    }

    @Test
    fun activityStartedWithinGraceDelayCancelsPauseAndResumesSync() = runTest {
        val tracker = tracker()
        tracker.onActivityStarted()
        tracker.onActivityStopped()
        advanceTimeBy(GRACE_MS / 2)

        tracker.onActivityStarted()
        advanceTimeBy(GRACE_MS * 2)

        assertEquals(0, pauses)
        assertEquals(2, resumes)
        assertTrue(tracker.isInForeground)
    }

    @Test
    fun stoppingOneOfTwoActivitiesKeepsSyncRunning() = runTest {
        val tracker = tracker()
        tracker.onActivityStarted()
        tracker.onActivityStarted()
        tracker.onActivityStopped()
        advanceTimeBy(GRACE_MS * 2)

        assertEquals(0, pauses)
        assertEquals(1, resumes)
    }

    @Test
    fun keepsSyncRunningWhileWorkerHoldsItAndPausesWhenWorkerEnds() = runTest {
        val tracker = tracker()
        val workerDone = CompletableDeferred<Unit>()
        tracker.onActivityStarted()
        val worker = launch { tracker.holdSync { workerDone.await() } }
        runCurrent()

        tracker.onActivityStopped()
        advanceTimeBy(GRACE_MS * 2)
        assertEquals(0, pauses)
        assertEquals(1, skippedPauses)

        workerDone.complete(Unit)
        worker.join()
        assertEquals(1, pauses)
    }

    @Test
    fun workerStartedDuringGraceDelayCancelsPendingPause() = runTest {
        val tracker = tracker()
        val workerDone = CompletableDeferred<Unit>()
        tracker.onActivityStarted()
        tracker.onActivityStopped()
        advanceTimeBy(GRACE_MS / 2)

        val worker = launch { tracker.holdSync { workerDone.await() } }
        advanceTimeBy(GRACE_MS * 2)
        assertEquals(0, pauses + skippedPauses)

        workerDone.complete(Unit)
        worker.join()
        assertEquals(1, pauses)
    }

    @Test
    fun workerEndingWithinGraceDelayLeavesPauseToGraceTimer() = runTest {
        val tracker = tracker()
        val workerDone = CompletableDeferred<Unit>()
        tracker.onActivityStarted()
        val worker = launch { tracker.holdSync { workerDone.await() } }
        runCurrent()
        tracker.onActivityStopped()
        advanceTimeBy(GRACE_MS / 2)

        workerDone.complete(Unit)
        worker.join()
        assertEquals(0, pauses)

        advanceTimeBy(GRACE_MS)
        assertEquals(1, pauses)
    }

    @Test
    fun activityReturningWithinGraceDelayAfterWorkerEndsKeepsSyncRunning() = runTest {
        val tracker = tracker()
        val workerDone = CompletableDeferred<Unit>()
        tracker.onActivityStarted()
        val worker = launch { tracker.holdSync { workerDone.await() } }
        runCurrent()
        tracker.onActivityStopped()
        workerDone.complete(Unit)
        worker.join()

        tracker.onActivityStarted()
        advanceTimeBy(GRACE_MS * 2)
        assertEquals(0, pauses)
    }

    @Test
    fun workerFinishingWhileAppIsVisibleDoesNotPauseSync() = runTest {
        val tracker = tracker()
        tracker.onActivityStarted()

        tracker.holdSync { }

        assertEquals(0, pauses)
        assertEquals(1, skippedPauses)
    }

    @Test
    fun overlappingWorkersPauseSyncOnlyWhenTheLastOneEnds() = runTest {
        val tracker = tracker()
        val firstDone = CompletableDeferred<Unit>()
        val secondDone = CompletableDeferred<Unit>()
        val first = launch { tracker.holdSync { firstDone.await() } }
        val second = launch { tracker.holdSync { secondDone.await() } }
        runCurrent()

        firstDone.complete(Unit)
        first.join()
        assertEquals(0, pauses)

        secondDone.complete(Unit)
        second.join()
        assertEquals(1, pauses)
    }

    private companion object {
        const val GRACE_MS = 5_000L
    }
}
