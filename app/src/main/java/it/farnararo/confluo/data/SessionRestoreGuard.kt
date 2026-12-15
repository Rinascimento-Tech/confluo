package it.farnararo.confluo.data

import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlin.coroutines.cancellation.CancellationException

internal suspend fun Mutex.restoreUnlessAttached(
    isAttached: () -> Boolean,
    restore: suspend () -> Boolean,
): Boolean = withLock {
    if (isAttached()) true else restore()
}

internal suspend fun <T : Any> restoreBuiltClient(
    build: suspend () -> T,
    restore: suspend (T) -> Unit,
    discard: (T) -> Unit,
): Result<Unit> {
    var builtClient: T? = null
    return try {
        val client = build()
        builtClient = client
        restore(client)
        Result.success(Unit)
    } catch (err: Exception) {
        builtClient?.let { runCatching { discard(it) } }
        if (err is CancellationException) throw err
        Result.failure(err)
    }
}
