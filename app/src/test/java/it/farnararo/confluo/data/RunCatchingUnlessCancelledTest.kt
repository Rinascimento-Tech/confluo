package it.farnararo.confluo.data

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class RunCatchingUnlessCancelledTest {

    @Test
    fun returnsSuccessWithTheBlockValue() = runTest {
        val result = runCatchingUnlessCancelled {
            yield()
            true
        }

        assertEquals(Result.success(true), result)
    }

    @Test
    fun capturesFailureThrownBySuspendingCall() = runTest {
        val result = runCatchingUnlessCancelled {
            yield()
            error("redaction rejected")
        }

        assertTrue(result.exceptionOrNull() is IllegalStateException)
    }

    @Test(expected = CancellationException::class)
    fun rethrowsCancellationInsteadOfCapturingIt() = runTest {
        runCatchingUnlessCancelled { throw CancellationException("cancelled") }
    }
}
