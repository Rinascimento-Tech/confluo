using System.Text.Json;
using Confluo.Core.Models;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class EmailLoginHelperTests
{
    [Fact]
    public void IsInputValid_ValidatesEmailAndPassword()
    {
        Assert.True(EmailLoginHelper.IsInputValid("user@example.com", "secret"));
        Assert.False(EmailLoginHelper.IsInputValid("not-an-email", "secret"));
        Assert.False(EmailLoginHelper.IsInputValid("user@localhost", "secret"));
        Assert.False(EmailLoginHelper.IsInputValid("user@example.com", "   "));
    }

    [Fact]
    public void BuildLoginCommand_ProducesValidJsonPayload()
    {
        var cmd = EmailLoginHelper.BuildLoginCommand(
            " user@example.com ",
            "p@ss\"w\\rd",
            "imap.example.com",
            "smtp.example.com",
            465);

        Assert.StartsWith("login ", cmd);
        using var doc = JsonDocument.Parse(cmd["login ".Length..]);
        Assert.Equal("user@example.com", doc.RootElement.GetProperty("email").GetString());
        Assert.Equal("p@ss\"w\\rd", doc.RootElement.GetProperty("password").GetString());
        Assert.Equal("imap.example.com", doc.RootElement.GetProperty("imap_host").GetString());
        Assert.Equal("smtp.example.com", doc.RootElement.GetProperty("smtp_host").GetString());
        Assert.Equal(465, doc.RootElement.GetProperty("smtp_port").GetInt32());
    }

    [Fact]
    public void ErrorMessage_MatchesOnlyExplicitEmailLoginFailure()
    {
        Assert.NotNull(EmailLoginHelper.ErrorMessage("Login email fallito: password errata"));
        Assert.NotNull(EmailLoginHelper.ErrorMessage("  LOGIN EMAIL FALLITO"));
        Assert.Null(EmailLoginHelper.ErrorMessage("Connesso a user@example.com"));
        Assert.Null(EmailLoginHelper.ErrorMessage(null));
    }

    [Fact]
    public void EmailNetworkDetection_AndOwnGhostExclusion()
    {
        Assert.Equal(
            BridgeNetwork.Email,
            BridgeNetworkDetector.DetectNetwork("", null, null, new[] { "@email_alice:ex" }));

        var ownGhosts = BridgeNetworkDetector.FindOwnBridgeGhostIds(
            new Dictionary<BridgeNetwork, List<HashSet<string>>>
            {
                [BridgeNetwork.Email] = new()
                {
                    new() { "@email_alice:ex" },
                    new() { "@email_alice:ex", "@email_bob:ex" },
                    new() { "@email_alice:ex", "@email_carol:ex" },
                },
            });
        Assert.Empty(ownGhosts);
    }
}
