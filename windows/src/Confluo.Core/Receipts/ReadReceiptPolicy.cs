using Confluo.Core.Models;

namespace Confluo.Core.Receipts;

public static class ReadReceiptPolicy
{
    private static readonly HashSet<string> KnownControlBots = new(StringComparer.OrdinalIgnoreCase)
    {
        "confluo_ai",
        "confluo-ai",
        "whatsappbot",
        "telegrambot",
        "signalbot",
        "discordbot",
        "slackbot",
        "instagrambot",
        "facebookbot",
        "metabot",
        "linkedinbot",
        "gmessagesbot",
        "imessagebot",
        "twitterbot",
        "xbot",
        "heisenbridge",
    };

    public static bool IsControlBotUserId(string userId)
    {
        if (string.IsNullOrWhiteSpace(userId))
        {
            return false;
        }

        var trimmed = userId.StartsWith('@') ? userId[1..] : userId;
        var colon = trimmed.IndexOf(':');
        var localpart = (colon >= 0 ? trimmed[..colon] : trimmed).ToLowerInvariant();
        if (string.IsNullOrEmpty(localpart))
        {
            return false;
        }

        return KnownControlBots.Contains(localpart) || localpart.EndsWith("bot", StringComparison.Ordinal);
    }

    public static bool IsExternalReader(string userId, string? selfUserId)
    {
        if (string.IsNullOrWhiteSpace(userId))
        {
            return false;
        }

        if (!string.IsNullOrEmpty(selfUserId) && string.Equals(userId, selfUserId, StringComparison.Ordinal))
        {
            return false;
        }

        return !IsControlBotUserId(userId);
    }

    public static bool ApplyReadReceipts(List<ChatMessage> messages, IReadOnlySet<string> readEventIds)
    {
        if (messages.Count == 0 || readEventIds.Count == 0)
        {
            return false;
        }

        var watermark = -1;
        for (var i = messages.Count - 1; i >= 0; i--)
        {
            var msg = messages[i];
            if (msg.IsReadByOthers || (msg.EventId is { Length: > 0 } eid && readEventIds.Contains(eid)))
            {
                watermark = i;
                break;
            }
        }

        if (watermark < 0)
        {
            return false;
        }

        var changed = false;
        for (var i = 0; i <= watermark; i++)
        {
            var msg = messages[i];
            if (msg.IsOwn && msg.SendStatus == SendStatus.Sent && !msg.IsReadByOthers)
            {
                messages[i] = msg with { IsReadByOthers = true };
                changed = true;
            }
        }

        return changed;
    }
}
