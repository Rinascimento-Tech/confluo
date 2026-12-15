package it.farnararo.confluo.data

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class SessionRestoreGuardTest {

    @Test
    fun concurrentRestoresAttachASingleClient() = runTest {
        val clientMutex = Mutex()
        var attachedClients = 0
        val restore: suspend () -> Boolean = {
            delay(100)
            attachedClients++
            true
        }

        val results = List(2) {
            async { clientMutex.restoreUnlessAttached(isAttached = { attachedClients > 0 }, restore = restore) }
        }.awaitAll()

        assertEquals(listOf(true, true), results)
        assertEquals(1, attachedClients)
    }

    @Test
    fun skipsRestoreWhenAClientIsAlreadyAttached() = runTest {
        var restoreCalls = 0

        val restored = Mutex().restoreUnlessAttached(isAttached = { true }) {
            restoreCalls++
            true
        }

        assertTrue(restored)
        assertEquals(0, restoreCalls)
    }

    @Test
    fun returnsRestoreResultWhenNoClientIsAttached() = runTest {
        val restored = Mutex().restoreUnlessAttached(isAttached = { false }) { false }

        assertFalse(restored)
    }

    @Test
    fun keepsTheClientWhenRestoreSucceeds() = runTest {
        val discarded = mutableListOf<String>()

        val result = restoreBuiltClient(build = { "client" }, restore = {}, discard = { discarded += it })

        assertTrue(result.isSuccess)
        assertEquals(emptyList<String>(), discarded)
    }

    @Test
    fun discardsTheClientAndReportsFailureWhenRestoreFails() = runTest {
        val discarded = mutableListOf<String>()
        val failure = IllegalStateException("restore failed")

        val result = restoreBuiltClient(build = { "client" }, restore = { throw failure }, discard = { discarded += it })

        assertSame(failure, result.exceptionOrNull())
        assertEquals(listOf("client"), discarded)
    }

    @Test
    fun reportsFailureWithoutDiscardingWhenBuildFails() = runTest {
        val discarded = mutableListOf<String>()

        val result = restoreBuiltClient<String>(
            build = { throw IllegalStateException("build failed") },
            restore = {},
            discard = { discarded += it },
        )

        assertTrue(result.isFailure)
        assertEquals(emptyList<String>(), discarded)
    }

    @Test
    fun discardsTheClientAndRethrowsWhenRestoreIsCancelled() = runTest {
        val discarded = mutableListOf<String>()
        val cancellation = CancellationException("cancelled")

        val thrown = runCatching {
            restoreBuiltClient(build = { "client" }, restore = { throw cancellation }, discard = { discarded += it })
        }.exceptionOrNull()

        assertSame(cancellation, thrown)
        assertEquals(listOf("client"), discarded)
    }

    @Test
    fun cancellingTheCallerDuringRestorePropagatesCancellation() = runTest {
        val discarded = mutableListOf<String>()
        val restoreStarted = CompletableDeferred<Unit>()

        val restoring = async {
            restoreBuiltClient(
                build = { "client" },
                restore = {
                    restoreStarted.complete(Unit)
                    awaitCancellation()
                },
                discard = { discarded += it },
            )
        }
        restoreStarted.await()
        restoring.cancel()
        restoring.join()

        assertTrue(restoring.isCancelled)
        assertEquals(listOf("client"), discarded)
    }
}
