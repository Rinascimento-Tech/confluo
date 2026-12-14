package it.farnararo.confluo.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MentionPolicyTest {

    private val alice = MentionCandidate("@alice:example.com", "Alice Rossi")
    private val bob = MentionCandidate("@whatsapp_393331234567:example.com", "Bob")
    private val bot = MentionCandidate("@whatsappbot:example.com", "WhatsApp Bot")

    @Test
    fun `extractActiveQuery detects @ at start or after space and ignores emails`() {
        val start = MentionPolicy.extractActiveQuery("@ali")
        assertNotNull(start)
        assertEquals(0, start!!.startIndex)
        assertEquals("ali", start.query)

        val mid = MentionPolicy.extractActiveQuery("Ciao @bo")
        assertNotNull(mid)
        assertEquals(5, mid!!.startIndex)
        assertEquals("bo", mid.query)

        assertNull(MentionPolicy.extractActiveQuery("scrivi a test@example.com"))
        assertNull(MentionPolicy.extractActiveQuery("ciao @alice come stai"))
    }

    @Test
    fun `filterCandidates excludes self and control bots and ranks prefix matches first`() {
        val results = MentionPolicy.filterCandidates(
            candidates = listOf(bob, alice, bot, MentionCandidate("@me:example.com", "Me")),
            query = "a",
            selfUserId = "@me:example.com",
        )
        assertEquals(listOf(alice, bob), results)

        val exact = MentionPolicy.filterCandidates(
            candidates = listOf(bob, alice, bot, MentionCandidate("@me:example.com", "Me")),
            query = "ali",
            selfUserId = "@me:example.com",
        )
        assertEquals(listOf(alice), exact)
    }

    @Test
    fun `applySelection replaces query with display name and trailing space`() {
        val query = MentionPolicy.extractActiveQuery("Ciao @ali")!!
        val (updated, cursor) = MentionPolicy.applySelection("Ciao @ali", query, alice)
        assertEquals("Ciao @Alice Rossi ", updated)
        assertEquals(updated.length, cursor)
    }

    @Test
    fun `buildOutgoingPayload generates matrix_to html and m_mentions user_ids`() {
        val payload = MentionPolicy.buildOutgoingPayload(
            body = "Ciao @Alice Rossi & @Bob <test>!",
            selectedMentions = listOf(alice, bob),
        )
        assertEquals(listOf(alice.userId, bob.userId), payload.mentionedUserIds)
        val html = payload.formattedHtml!!
        assertTrue(html.contains("https://matrix.to/#/%40alice%3Aexample.com"))
        assertTrue(html.contains(">Alice Rossi</a>"))
        assertTrue(html.contains("&amp;"))
        assertTrue(html.contains("&lt;test&gt;"))
    }

    @Test
    fun `buildOutgoingPayload omits removed mentions`() {
        val payload = MentionPolicy.buildOutgoingPayload(
            body = "Ciao a tutti",
            selectedMentions = listOf(alice),
        )
        assertNull(payload.formattedHtml)
        assertTrue(payload.mentionedUserIds.isEmpty())
    }
}
