using Confluo.Core.Mentions;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class MentionPolicyTests
{
    [Fact]
    public void ExtractActiveQuery_DetectsMentionAndIgnoresEmails()
    {
        var q = MentionPolicy.ExtractActiveQuery("Ciao @ali");
        Assert.NotNull(q);
        Assert.Equal("ali", q!.Query);
        Assert.Null(MentionPolicy.ExtractActiveQuery("test@example.com"));
        Assert.Null(MentionPolicy.ExtractActiveQuery("ciao @alice oggi"));
    }

    [Fact]
    public void FilterCandidates_ExcludesSelfAndBots()
    {
        var candidates = new[]
        {
            new MentionCandidate("@alice:ex", "Alice"),
            new MentionCandidate("@whatsappbot:ex", "WhatsApp Bot"),
            new MentionCandidate("@me:ex", "Me"),
        };
        var filtered = MentionPolicy.FilterCandidates(candidates, "a", "@me:ex");
        Assert.Single(filtered);
        Assert.Equal("@alice:ex", filtered[0].UserId);
    }

    [Fact]
    public void BuildOutgoingPayload_GeneratesHtmlAndMentions()
    {
        var alice = new MentionCandidate("@alice:ex", "Alice Rossi");
        var payload = MentionPolicy.BuildOutgoingPayload("Ciao @Alice Rossi <ok>!", new[] { alice });
        Assert.Equal(new[] { "@alice:ex" }, payload.MentionedUserIds);
        Assert.Contains("https://matrix.to/#/%40alice%3Aex", payload.FormattedHtml);
        Assert.Contains(">Alice Rossi</a>", payload.FormattedHtml);
        Assert.Contains("&lt;ok&gt;", payload.FormattedHtml);
    }
}
