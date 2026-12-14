using System.Text.Json;
using System.Text.Json.Serialization;
using Confluo.Core.Models;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class SharedBridgeDetectionFixtureTests
{
    private sealed class FixtureBundle
    {
        [JsonPropertyName("network_detection")]
        public List<NetworkCase> NetworkDetection { get; set; } = new();

        [JsonPropertyName("bot_rooms")]
        public List<BotRoomCase> BotRooms { get; set; } = new();

        [JsonPropertyName("whatsapp_status")]
        public List<WhatsAppStatusCase> WhatsAppStatus { get; set; } = new();
    }

    private sealed class NetworkCase
    {
        [JsonPropertyName("name")]
        public string Name { get; set; } = string.Empty;

        [JsonPropertyName("display_name")]
        public string? DisplayName { get; set; }

        [JsonPropertyName("topic")]
        public string? Topic { get; set; }

        [JsonPropertyName("canonical_alias")]
        public string? CanonicalAlias { get; set; }

        [JsonPropertyName("member_user_ids")]
        public List<string> MemberUserIds { get; set; } = new();

        [JsonPropertyName("expected_network")]
        public string ExpectedNetwork { get; set; } = string.Empty;
    }

    private sealed class BotRoomCase
    {
        [JsonPropertyName("name")]
        public string Name { get; set; } = string.Empty;

        [JsonPropertyName("display_name")]
        public string? DisplayName { get; set; }

        [JsonPropertyName("member_user_ids")]
        public List<string> MemberUserIds { get; set; } = new();

        [JsonPropertyName("last_message")]
        public string? LastMessage { get; set; }

        [JsonPropertyName("is_direct")]
        public bool IsDirect { get; set; }

        [JsonPropertyName("joined_members_count")]
        public int? JoinedMembersCount { get; set; }

        [JsonPropertyName("expected_is_bot_room")]
        public bool ExpectedIsBotRoom { get; set; }
    }

    private sealed class WhatsAppStatusCase
    {
        [JsonPropertyName("name")]
        public string Name { get; set; } = string.Empty;

        [JsonPropertyName("display_name")]
        public string? DisplayName { get; set; }

        [JsonPropertyName("topic")]
        public string? Topic { get; set; }

        [JsonPropertyName("canonical_alias")]
        public string? CanonicalAlias { get; set; }

        [JsonPropertyName("expected_is_whatsapp_status")]
        public bool ExpectedIsWhatsAppStatus { get; set; }
    }

    private static string LocateFixture()
    {
        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        for (var i = 0; i < 10 && dir is not null; i++)
        {
            var candidate = Path.Combine(dir.FullName, "shared", "test-fixtures", "bridge_detection.json");
            if (File.Exists(candidate))
            {
                return candidate;
            }
            dir = dir.Parent;
        }

        throw new FileNotFoundException("Could not locate shared/test-fixtures/bridge_detection.json");
    }

    private static BridgeNetwork ParseExpectedNetwork(string code) => code switch
    {
        "WHATSAPP" => BridgeNetwork.WhatsApp,
        "TELEGRAM" => BridgeNetwork.Telegram,
        "SIGNAL" => BridgeNetwork.Signal,
        "INSTAGRAM" => BridgeNetwork.Instagram,
        "MESSENGER" => BridgeNetwork.Messenger,
        "DISCORD" => BridgeNetwork.Discord,
        "SLACK" => BridgeNetwork.Slack,
        "LINKEDIN" => BridgeNetwork.LinkedIn,
        "SUBITO" => BridgeNetwork.Subito,
        "VINTED" => BridgeNetwork.Vinted,
        "EBAY" => BridgeNetwork.Ebay,
        "AIRBNB" => BridgeNetwork.Airbnb,
        "WALLAPOP" => BridgeNetwork.Wallapop,
        "EMAIL" => BridgeNetwork.Email,
        "CLAUDE" => BridgeNetwork.Claude,
        "CHATGPT" => BridgeNetwork.ChatGpt,
        "MATRIX" => BridgeNetwork.Matrix,
        _ => throw new InvalidOperationException($"Unsupported expected_network: {code}"),
    };

    [Fact]
    public void SharedBridgeDetectionFixtures_MatchWindowsDetector()
    {
        var json = File.ReadAllText(LocateFixture());
        var bundle = JsonSerializer.Deserialize<FixtureBundle>(json)
            ?? throw new InvalidOperationException("Invalid fixture JSON");

        foreach (var tc in bundle.NetworkDetection)
        {
            var actual = BridgeNetworkDetector.DetectNetwork(
                tc.DisplayName,
                tc.Topic,
                tc.CanonicalAlias,
                tc.MemberUserIds);
            Assert.Equal(ParseExpectedNetwork(tc.ExpectedNetwork), actual);
        }

        foreach (var tc in bundle.BotRooms)
        {
            var actual = BridgeNetworkDetector.IsBridgeBotRoom(
                tc.DisplayName,
                tc.MemberUserIds,
                tc.LastMessage,
                tc.IsDirect,
                tc.JoinedMembersCount);
            Assert.Equal(tc.ExpectedIsBotRoom, actual);
        }

        foreach (var tc in bundle.WhatsAppStatus)
        {
            var actual = BridgeNetworkDetector.IsWhatsAppStatusRoom(
                tc.DisplayName,
                tc.Topic,
                tc.CanonicalAlias);
            Assert.Equal(tc.ExpectedIsWhatsAppStatus, actual);
        }
    }
}
