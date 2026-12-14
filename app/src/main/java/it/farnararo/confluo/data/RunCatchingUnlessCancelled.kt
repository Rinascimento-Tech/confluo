package it.farnararo.confluo.data

import kotlin.coroutines.cancellation.CancellationException

internal inline fun <T> runCatchingUnlessCancelled(block: () -> T): Result<T> =
    runCatching(block).onFailure { if (it is CancellationException) throw it }
