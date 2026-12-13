package it.farnararo.confluo.push

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PushCoverageTest {

    @Test
    fun runsTheFirstCheckEvenWithoutRecordedPushes() {
        assertFalse(PushCoverage().allPushesCovered())
    }

    @Test
    fun pushesReceivedBeforeACheckAreCoveredByIt() = runTest {
        val coverage = PushCoverage()
        repeat(3) { coverage.onPushReceived() }

        val result = coverage.cover { "checked" }

        assertEquals("checked", result)
        assertTrue(coverage.allPushesCovered())
    }

    @Test
    fun pushReceivedDuringACheckNeedsAnotherCheck() = runTest {
        val coverage = PushCoverage()
        coverage.onPushReceived()

        coverage.cover { coverage.onPushReceived() }

        assertFalse(coverage.allPushesCovered())
    }

    @Test
    fun burstOfPushesDuringACheckIsCoveredBySingleFollowUpCheck() = runTest {
        val coverage = PushCoverage()
        coverage.onPushReceived()
        coverage.cover { repeat(5) { coverage.onPushReceived() } }

        coverage.cover { }

        assertTrue(coverage.allPushesCovered())
    }

    @Test
    fun failedCheckDoesNotMarkPushesAsCovered() = runTest {
        val coverage = PushCoverage()
        coverage.onPushReceived()

        runCatching { coverage.cover { error("sync failed") } }

        assertFalse(coverage.allPushesCovered())
    }
}
