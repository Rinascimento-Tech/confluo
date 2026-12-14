package it.farnararo.confluo.data

import java.net.URLEncoder

data class MentionCandidate(
    val userId: String,
    val displayName: String,
) {
    val handle: String
        get() = userId.removePrefix("@").substringBefore(':')
}

data class ActiveMentionQuery(
    val startIndex: Int,
    val endIndex: Int,
    val query: String,
)

data class OutgoingMentionPayload(
    val plainBody: String,
    val formattedHtml: String?,
    val mentionedUserIds: List<String>,
)

object MentionPolicy {
    private const val MAX_QUERY_LENGTH = 40

    fun extractActiveQuery(text: String, cursorIndex: Int = text.length): ActiveMentionQuery? {
        val safeCursor = cursorIndex.coerceIn(0, text.length)
        var i = safeCursor - 1
        while (i >= 0) {
            val ch = text[i]
            if (ch == '@') {
                val precededByBoundary = i == 0 || text[i - 1].isWhitespace() || text[i - 1] in "([,;:{"
                if (!precededByBoundary) return null
                val query = text.substring(i + 1, safeCursor)
                if (query.length > MAX_QUERY_LENGTH || query.contains('\n')) return null
                return ActiveMentionQuery(startIndex = i, endIndex = safeCursor, query = query)
            }
            if (ch.isWhitespace()) {
                return null
            }
            i--
        }
        return null
    }

    fun filterCandidates(
        candidates: List<MentionCandidate>,
        query: String,
        selfUserId: String? = null,
        maxResults: Int = 6,
    ): List<MentionCandidate> {
        val q = query.trim().lowercase()
        return candidates
            .asSequence()
            .filter { candidate ->
                candidate.userId.isNotBlank() &&
                    candidate.userId != selfUserId &&
                    !isControlBotUserId(candidate.userId)
            }
            .distinctBy { it.userId }
            .filter { candidate ->
                q.isEmpty() ||
                    candidate.displayName.lowercase().contains(q) ||
                    candidate.handle.lowercase().contains(q) ||
                    candidate.userId.lowercase().contains(q)
            }
            .sortedWith(
                compareByDescending<MentionCandidate> {
                    q.isNotEmpty() && it.displayName.lowercase().startsWith(q)
                }.thenBy { it.displayName.lowercase() },
            )
            .take(maxResults)
            .toList()
    }

    fun applySelection(
        text: String,
        activeQuery: ActiveMentionQuery,
        candidate: MentionCandidate,
    ): Pair<String, Int> {
        val insertion = "@${candidate.displayName} "
        val before = text.substring(0, activeQuery.startIndex)
        val after = text.substring(activeQuery.endIndex)
        val newText = before + insertion + after
        return newText to (before.length + insertion.length)
    }

    fun buildOutgoingPayload(
        body: String,
        selectedMentions: List<MentionCandidate>,
    ): OutgoingMentionPayload {
        if (selectedMentions.isEmpty() || body.isBlank()) {
            return OutgoingMentionPayload(body, null, emptyList())
        }

        val active = selectedMentions
            .filter { it.userId.isNotBlank() && !isControlBotUserId(it.userId) }
            .distinctBy { it.userId }
            .filter { it.displayName.isNotBlank() && body.contains("@${it.displayName}") }
            .sortedByDescending { it.displayName.length }

        if (active.isEmpty()) {
            return OutgoingMentionPayload(body, null, emptyList())
        }

        val tokens = active.map { "@${it.displayName}" to it }
        val html = StringBuilder()
        val matchedUserIds = LinkedHashSet<String>()
        var idx = 0
        while (idx < body.length) {
            val match = tokens.firstOrNull { (token, _) ->
                body.startsWith(token, startIndex = idx) &&
                    (idx == 0 || body[idx - 1].isWhitespace() || body[idx - 1] in "([,;:{") &&
                    (idx + token.length == body.length || !body[idx + token.length].isLetterOrDigit())
            }
            if (match != null) {
                val (token, candidate) = match
                matchedUserIds.add(candidate.userId)
                val encodedId = URLEncoder.encode(candidate.userId, Charsets.UTF_8.name())
                    .replace("+", "%20")
                html.append("<a href=\"https://matrix.to/#/").append(encodedId).append("\">")
                    .append(escapeHtml(candidate.displayName))
                    .append("</a>")
                idx += token.length
            } else {
                appendEscapedChar(html, body[idx])
                idx++
            }
        }

        if (matchedUserIds.isEmpty()) {
            return OutgoingMentionPayload(body, null, emptyList())
        }

        return OutgoingMentionPayload(
            plainBody = body,
            formattedHtml = html.toString(),
            mentionedUserIds = matchedUserIds.toList(),
        )
    }

    private fun isControlBotUserId(userId: String): Boolean {
        val localpart = userId.removePrefix("@").substringBefore(':').lowercase()
        return localpart == "confluo_ai" || localpart == "confluo-ai" ||
            localpart == "heisenbridge" || localpart.endsWith("bot")
    }

    private fun escapeHtml(raw: String): String {
        val sb = StringBuilder(raw.length)
        for (ch in raw) {
            appendEscapedChar(sb, ch)
        }
        return sb.toString()
    }

    private fun appendEscapedChar(sb: StringBuilder, ch: Char) {
        when (ch) {
            '&' -> sb.append("&amp;")
            '<' -> sb.append("&lt;")
            '>' -> sb.append("&gt;")
            '"' -> sb.append("&quot;")
            '\'' -> sb.append("&#39;")
            '\n' -> sb.append("<br/>")
            else -> sb.append(ch)
        }
    }
}
