using Confluo.Core.Models;
using Confluo.Core.Notifications;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class NotificationPolicyTests
{
    private static readonly DateTimeOffset Now = DateTimeOffset.FromUnixTimeMilliseconds(1_800_000_000_000);

    private static ChatRoomSummary Room(
        string id,
        BridgeNetwork network = BridgeNetwork.Matrix,
        bool isLowPriority = false,
        bool isBotRoom = false,
        bool isWhatsAppStatus = false) =>
        new(
            Id: id,
            DisplayName: id,
            LastMessage: "Ciao!",
            LastTimestampMs: Now.ToUnixTimeMilliseconds(),
            UnreadCount: 1,
            IsMarkedUnread: false,
            IsEncrypted: false,
            IsDirect: true,
            IsPinned: false,
            IsLowPriority: isLowPriority,
            Network: network,
            AvatarUrl: null,
            IsBridgeBotRoom: isBotRoom,
            MemberUserIds: Array.Empty<string>(),
            IsWhatsAppStatus: isWhatsAppStatus);

    private static ChatMessage Message(long timestampMs, bool isOwn = false) =>
        new("m1", "$m1", "@alice:example.org", "Alice", null, isOwn, timestampMs, "Ciao!", MessageKind.Text);

    [Fact]
    public void IsStaleBackfill_OnlyForMessagesOlderThanFiveMinutes()
    {
        var nowMs = Now.ToUnixTimeMilliseconds();

        Assert.True(NotificationPolicy.IsStaleBackfill(nowMs - 10 * 60 * 1000, Now));
        Assert.False(NotificationPolicy.IsStaleBackfill(nowMs - 5 * 60 * 1000, Now));
        Assert.False(NotificationPolicy.IsStaleBackfill(nowMs - 60 * 1000, Now));
        Assert.False(NotificationPolicy.IsStaleBackfill(0, Now));
    }

    [Fact]
    public void ShouldNotify_AllowsLiveMessageInSettledRoom()
    {
        var message = Message(Now.ToUnixTimeMilliseconds());

        Assert.True(NotificationPolicy.ShouldNotify(Room("!r1"), message, openRoomId: "!other", isBridgeBurst: false, Now));
    }

    [Fact]
    public void ShouldNotify_SuppressesOpenRoom()
    {
        var message = Message(Now.ToUnixTimeMilliseconds());

        Assert.False(NotificationPolicy.ShouldNotify(Room("!r1"), message, openRoomId: "!r1", isBridgeBurst: false, Now));
    }

    [Fact]
    public void ShouldNotify_SuppressesLowPriorityRoom()
    {
        var message = Message(Now.ToUnixTimeMilliseconds());

        Assert.False(NotificationPolicy.ShouldNotify(Room("!r1", isLowPriority: true), message, null, false, Now));
    }

    [Fact]
    public void ShouldNotify_SuppressesStaleBackfill()
    {
        var message = Message(Now.ToUnixTimeMilliseconds() - 10 * 60 * 1000);

        Assert.False(NotificationPolicy.ShouldNotify(Room("!r1", BridgeNetwork.Telegram), message, null, false, Now));
    }

    [Fact]
    public void ShouldNotify_SuppressesBridgeBurst()
    {
        var message = Message(Now.ToUnixTimeMilliseconds());

        Assert.False(NotificationPolicy.ShouldNotify(Room("!r1", BridgeNetwork.WhatsApp), message, null, isBridgeBurst: true, Now));
    }

    [Fact]
    public void ShouldNotify_SuppressesOwnMessagesAndNonConversations()
    {
        var nowMs = Now.ToUnixTimeMilliseconds();

        Assert.False(NotificationPolicy.ShouldNotify(Room("!r1"), Message(nowMs, isOwn: true), null, false, Now));
        Assert.False(NotificationPolicy.ShouldNotify(Room("!bot", isBotRoom: true), Message(nowMs), null, false, Now));
        Assert.False(NotificationPolicy.ShouldNotify(Room("!st", isWhatsAppStatus: true), Message(nowMs), null, false, Now));
    }

    [Fact]
    public void ShouldCollapse_OnlyAboveThreeNotifications()
    {
        Assert.False(NotificationPolicy.ShouldCollapse(3));
        Assert.True(NotificationPolicy.ShouldCollapse(4));
        Assert.Equal("4 nuovi messaggi non letti", NotificationPolicy.BatchSummaryBody(4));
    }

    [Fact]
    public void CountNewBridgeRooms_CountsOnlyUnknownBridgedConversations()
    {
        var known = new HashSet<string> { "!known" };
        var incoming = new[]
        {
            Room("!wa1", BridgeNetwork.WhatsApp),
            Room("!wa2", BridgeNetwork.WhatsApp),
            Room("!known", BridgeNetwork.WhatsApp),
            Room("!wabot", BridgeNetwork.WhatsApp, isBotRoom: true),
            Room("!wastatus", BridgeNetwork.WhatsApp, isWhatsAppStatus: true),
            Room("!tg1", BridgeNetwork.Telegram),
            Room("!mx1"),
        };

        var counts = NotificationPolicy.CountNewBridgeRooms(incoming, known.Contains);

        Assert.Equal(2, counts[BridgeNetwork.WhatsApp]);
        Assert.Equal(1, counts[BridgeNetwork.Telegram]);
        Assert.False(counts.ContainsKey(BridgeNetwork.Matrix));
    }
}
