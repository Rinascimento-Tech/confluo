package it.farnararo.confluo.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class VoicePlaybackStateTest {

    @Before
    fun setUp() {
        ActiveVoicePlaybackCoordinator.resetForTests()
    }

    @Test
    fun `speed cycles 1x to 1_5x to 2x and wraps`() {
        assertEquals(VoicePlaybackSpeed.X1_5, VoicePlaybackSpeed.X1.next())
        assertEquals(VoicePlaybackSpeed.X2, VoicePlaybackSpeed.X1_5.next())
        assertEquals(VoicePlaybackSpeed.X1, VoicePlaybackSpeed.X2.next())
    }

    @Test
    fun `formatDuration handles zero seconds minutes and hours`() {
        assertEquals("0:00", VoicePlaybackFormatter.formatDuration(0L))
        assertEquals("0:00", VoicePlaybackFormatter.formatDuration(-500L))
        assertEquals("0:09", VoicePlaybackFormatter.formatDuration(9_000L))
        assertEquals("2:05", VoicePlaybackFormatter.formatDuration(125_000L))
        assertEquals("1:01:05", VoicePlaybackFormatter.formatDuration(3_665_000L))
    }

    @Test
    fun `progressFraction clamps and handles zero duration`() {
        assertEquals(0f, VoicePlaybackFormatter.progressFraction(1000L, 0L), 0.001f)
        assertEquals(0.5f, VoicePlaybackFormatter.progressFraction(5000L, 10_000L), 0.001f)
        assertEquals(1f, VoicePlaybackFormatter.progressFraction(15_000L, 10_000L), 0.001f)
        assertEquals(2500L, VoicePlaybackFormatter.positionFromFraction(0.25f, 10_000L))
    }

    @Test
    fun `coordinator pauses previous active player when another requests focus`() {
        var firstPaused = false
        var secondPaused = false

        ActiveVoicePlaybackCoordinator.requestFocus("msg-1") { firstPaused = true }
        assertFalse(firstPaused)

        ActiveVoicePlaybackCoordinator.requestFocus("msg-2") { secondPaused = true }
        assertTrue(firstPaused)
        assertFalse(secondPaused)

        ActiveVoicePlaybackCoordinator.releaseFocus("msg-2")
        ActiveVoicePlaybackCoordinator.requestFocus("msg-3") {}
        assertFalse(secondPaused)
    }

    @Test
    fun `coordinator tracks listened voice keys`() {
        assertFalse(ActiveVoicePlaybackCoordinator.isListened("\$ev1"))
        ActiveVoicePlaybackCoordinator.markListened("\$ev1")
        assertTrue(ActiveVoicePlaybackCoordinator.isListened("\$ev1"))
    }
}
