package it.farnararo.confluo.ui

import java.util.concurrent.ConcurrentHashMap

enum class VoicePlaybackSpeed(val multiplier: Float, val label: String) {
    X1(1.0f, "1x"),
    X1_5(1.5f, "1.5x"),
    X2(2.0f, "2x"),
    ;

    fun next(): VoicePlaybackSpeed = when (this) {
        X1 -> X1_5
        X1_5 -> X2
        X2 -> X1
    }
}

enum class VoicePlaybackPhase {
    IDLE,
    LOADING,
    PLAYING,
    PAUSED,
    ERROR,
}

object VoicePlaybackFormatter {
    fun formatDuration(ms: Long): String {
        val totalSeconds = (ms.coerceAtLeast(0L) / 1000L).toInt()
        val hours = totalSeconds / 3600
        val minutes = (totalSeconds % 3600) / 60
        val seconds = totalSeconds % 60
        return if (hours > 0) {
            "%d:%02d:%02d".format(hours, minutes, seconds)
        } else {
            "%d:%02d".format(minutes, seconds)
        }
    }

    fun progressFraction(positionMs: Long, durationMs: Long): Float {
        if (durationMs <= 0L) return 0f
        return (positionMs.toFloat() / durationMs.toFloat()).coerceIn(0f, 1f)
    }

    fun positionFromFraction(fraction: Float, durationMs: Long): Long {
        if (durationMs <= 0L) return 0L
        return (fraction.coerceIn(0f, 1f) * durationMs).toLong()
    }
}

/**
 * Ensures at most one voice message plays at a time across chat bubbles and tracks
 * listened message keys in memory for the current session.
 */
object ActiveVoicePlaybackCoordinator {
    private val lock = Any()
    private var activeOwnerId: String? = null
    private var activePauseCallback: (() -> Unit)? = null
    private val listenedKeys = ConcurrentHashMap.newKeySet<String>()

    fun requestFocus(ownerId: String, onPause: () -> Unit) {
        val previousPause: (() -> Unit)?
        synchronized(lock) {
            previousPause = if (activeOwnerId != null && activeOwnerId != ownerId) {
                activePauseCallback
            } else {
                null
            }
            activeOwnerId = ownerId
            activePauseCallback = onPause
        }
        previousPause?.invoke()
    }

    fun releaseFocus(ownerId: String) {
        synchronized(lock) {
            if (activeOwnerId == ownerId) {
                activeOwnerId = null
                activePauseCallback = null
            }
        }
    }

    fun markListened(key: String) {
        if (key.isNotBlank()) {
            listenedKeys.add(key)
        }
    }

    fun isListened(key: String): Boolean = listenedKeys.contains(key)

    internal fun resetForTests() {
        synchronized(lock) {
            activeOwnerId = null
            activePauseCallback = null
        }
        listenedKeys.clear()
    }
}
