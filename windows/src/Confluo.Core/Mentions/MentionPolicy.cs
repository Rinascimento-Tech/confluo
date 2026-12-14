using System.Text;

namespace Confluo.Core.Mentions;

public sealed record MentionCandidate(string UserId, string DisplayName)
{
    public string Handle
    {
        get
        {
            var trimmed = UserId.StartsWith('@') ? UserId[1..] : UserId;
            var colon = trimmed.IndexOf(':');
            return colon >= 0 ? trimmed[..colon] : trimmed;
        }
    }
}

public sealed record ActiveMentionQuery(int StartIndex, int EndIndex, string Query);

public sealed record OutgoingMentionPayload(
    string PlainBody,
    string? FormattedHtml,
    IReadOnlyList<string> MentionedUserIds);

public static class MentionPolicy
{
    private const int MaxQueryLength = 40;

    public static ActiveMentionQuery? ExtractActiveQuery(string text, int? cursorIndex = null)
    {
        if (string.IsNullOrEmpty(text))
        {
            return null;
        }

        var safeCursor = Math.Clamp(cursorIndex ?? text.Length, 0, text.Length);
        for (var i = safeCursor - 1; i >= 0; i--)
        {
            var ch = text[i];
            if (ch == '@')
            {
                var precededByBoundary = i == 0 || char.IsWhiteSpace(text[i - 1]) || "([,;:{".Contains(text[i - 1]);
                if (!precededByBoundary)
                {
                    return null;
                }

                var query = text[(i + 1)..safeCursor];
                if (query.Length > MaxQueryLength || query.Contains('\n'))
                {
                    return null;
                }

                return new ActiveMentionQuery(i, safeCursor, query);
            }

            if (char.IsWhiteSpace(ch))
            {
                return null;
            }
        }

        return null;
    }

    public static IReadOnlyList<MentionCandidate> FilterCandidates(
        IEnumerable<MentionCandidate> candidates,
        string query,
        string? selfUserId = null,
        int maxResults = 6)
    {
        var q = query.Trim().ToLowerInvariant();
        var seen = new HashSet<string>(StringComparer.Ordinal);
        return candidates
            .Where(c =>
                !string.IsNullOrWhiteSpace(c.UserId) &&
                !string.Equals(c.UserId, selfUserId, StringComparison.Ordinal) &&
                !IsControlBotUserId(c.UserId) &&
                seen.Add(c.UserId))
            .Where(c =>
                string.IsNullOrEmpty(q) ||
                c.DisplayName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                c.Handle.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                c.UserId.Contains(q, StringComparison.OrdinalIgnoreCase))
            .OrderByDescending(c => !string.IsNullOrEmpty(q) && c.DisplayName.StartsWith(q, StringComparison.OrdinalIgnoreCase))
            .ThenBy(c => c.DisplayName, StringComparer.OrdinalIgnoreCase)
            .Take(maxResults)
            .ToList();
    }

    public static (string Text, int Cursor) ApplySelection(
        string text,
        ActiveMentionQuery activeQuery,
        MentionCandidate candidate)
    {
        var insertion = $"@{candidate.DisplayName} ";
        var before = text[..activeQuery.StartIndex];
        var after = text[activeQuery.EndIndex..];
        return (before + insertion + after, before.Length + insertion.Length);
    }

    public static OutgoingMentionPayload BuildOutgoingPayload(
        string body,
        IReadOnlyList<MentionCandidate>? selectedMentions)
    {
        if (selectedMentions is null || selectedMentions.Count == 0 || string.IsNullOrWhiteSpace(body))
        {
            return new OutgoingMentionPayload(body, null, Array.Empty<string>());
        }

        var seen = new HashSet<string>(StringComparer.Ordinal);
        var active = selectedMentions
            .Where(c =>
                !string.IsNullOrWhiteSpace(c.UserId) &&
                !IsControlBotUserId(c.UserId) &&
                !string.IsNullOrWhiteSpace(c.DisplayName) &&
                seen.Add(c.UserId))
            .Select(c => (Candidate: c, Token: $"@{c.DisplayName}"))
            .Where(pair => body.Contains(pair.Token, StringComparison.Ordinal))
            .OrderByDescending(pair => pair.Token.Length)
            .ToList();

        if (active.Count == 0)
        {
            return new OutgoingMentionPayload(body, null, Array.Empty<string>());
        }

        var html = new StringBuilder(body.Length + 64);
        var matchedIds = new List<string>();
        var matchedSet = new HashSet<string>(StringComparer.Ordinal);
        var idx = 0;

        while (idx < body.Length)
        {
            (MentionCandidate Candidate, string Token)? matched = null;
            foreach (var item in active)
            {
                if (!body.AsSpan(idx).StartsWith(item.Token.AsSpan(), StringComparison.Ordinal))
                {
                    continue;
                }

                var prevOk = idx == 0 || char.IsWhiteSpace(body[idx - 1]) || "([,;:{".Contains(body[idx - 1]);
                var afterIdx = idx + item.Token.Length;
                var nextOk = afterIdx == body.Length || !char.IsLetterOrDigit(body[afterIdx]);
                if (prevOk && nextOk)
                {
                    matched = item;
                    break;
                }
            }

            if (matched is { } hit)
            {
                if (matchedSet.Add(hit.Candidate.UserId))
                {
                    matchedIds.Add(hit.Candidate.UserId);
                }

                html.Append("<a href=\"https://matrix.to/#/")
                    .Append(Uri.EscapeDataString(hit.Candidate.UserId))
                    .Append("\">")
                    .Append(EscapeHtml(hit.Candidate.DisplayName))
                    .Append("</a>");
                idx += hit.Token.Length;
            }
            else
            {
                AppendEscapedChar(html, body[idx]);
                idx++;
            }
        }

        if (matchedIds.Count == 0)
        {
            return new OutgoingMentionPayload(body, null, Array.Empty<string>());
        }

        return new OutgoingMentionPayload(body, html.ToString(), matchedIds);
    }

    private static bool IsControlBotUserId(string userId)
    {
        var trimmed = userId.StartsWith('@') ? userId[1..] : userId;
        var colon = trimmed.IndexOf(':');
        var localpart = (colon >= 0 ? trimmed[..colon] : trimmed).ToLowerInvariant();
        return localpart is "confluo_ai" or "confluo-ai" or "heisenbridge"
            || localpart.EndsWith("bot", StringComparison.Ordinal);
    }

    private static string EscapeHtml(string raw)
    {
        var sb = new StringBuilder(raw.Length);
        foreach (var ch in raw)
        {
            AppendEscapedChar(sb, ch);
        }

        return sb.ToString();
    }

    private static void AppendEscapedChar(StringBuilder sb, char ch)
    {
        switch (ch)
        {
            case '&': sb.Append("&amp;"); break;
            case '<': sb.Append("&lt;"); break;
            case '>': sb.Append("&gt;"); break;
            case '"': sb.Append("&quot;"); break;
            case '\'': sb.Append("&#39;"); break;
            case '\n': sb.Append("<br/>"); break;
            default: sb.Append(ch); break;
        }
    }
}
