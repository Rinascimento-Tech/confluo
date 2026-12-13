using Confluo.Core.Models;
using Confluo.Core.ViewModels;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class ConfluoViewModelNotificationTests : IDisposable
{
    private DateTimeOffset _now = DateTimeOffset.FromUnixTimeMilliseconds(1_800_000_000_000);
    private readonly ConfluoViewModel _viewModel;
    private readonly List<string> _notifiedRoomIds = new();
    private readonly List<int> _collapsedCounts = new();
    private int _batchNumber;

    public ConfluoViewModelNotificationTests()
    {
        _viewModel = new ConfluoViewModel(
            new ConfluoViewModelTests.FakeMatrixClient(),
            new ConfluoViewModelTests.InMemoryCredentialStore(),
            () => _now);
        _viewModel.NewIncomingMessage += (room, _) => _notifiedRoomIds.Add(room.Id);
        _viewModel.IncomingMessagesCollapsed += count => _collapsedCounts.Add(count);
    }

    public void Dispose() => _viewModel.Dispose();

    private long NowMs => _now.ToUnixTimeMilliseconds();

    private static RoomSyncUpdate RoomWithMessage(
        string id,
        BridgeNetwork network,
        long messageTimestampMs,
        bool isLowPriority = false,
        bool hasRoomTags = true)
    {
        var summary = new ChatRoomSummary(
            Id: id,
            DisplayName: $"Room {id}",
            LastMessage: "Ciao!",
            LastTimestampMs: messageTimestampMs,
            UnreadCount: 1,
            IsMarkedUnread: false,
            IsEncrypted: false,
            IsDirect: true,
            IsPinned: false,
            IsLowPriority: isLowPriority,
            Network: network,
            AvatarUrl: null,
            IsBridgeBotRoom: false,
            MemberUserIds: new[] { "@me:example.org" });
        var message = new ChatMessage(
            $"{id}-{messageTimestampMs}",
            $"${id}-{messageTimestampMs}",
            "@alice:example.org",
            "Alice",
            null,
            false,
            messageTimestampMs,
            "Ciao!",
            MessageKind.Text);
        return new RoomSyncUpdate(summary, new[] { message }, null, Array.Empty<string>(), hasRoomTags);
    }

    private (List<string> Notified, List<int> Collapsed) Apply(params RoomSyncUpdate[] rooms)
    {
        _notifiedRoomIds.Clear();
        _collapsedCounts.Clear();
        _batchNumber++;
        _viewModel.ApplySyncResult(new SyncResult($"b{_batchNumber}", rooms, Array.Empty<string>(), Array.Empty<string>()));
        return (_notifiedRoomIds.ToList(), _collapsedCounts.ToList());
    }

    [Fact]
    public void ApplySyncResult_SuppressesInitialSyncStaleBackfillAndBridgeSyncThenNotifiesLiveMessages()
    {
        Assert.Empty(Apply(RoomWithMessage("!r1", BridgeNetwork.WhatsApp, NowMs)).Notified);

        Assert.Empty(Apply(RoomWithMessage("!r2", BridgeNetwork.Telegram, NowMs - 10 * 60 * 1000)).Notified);

        Assert.Empty(Apply(
            RoomWithMessage("!wa1", BridgeNetwork.WhatsApp, NowMs),
            RoomWithMessage("!wa2", BridgeNetwork.WhatsApp, NowMs)).Notified);
        _now = _now.AddSeconds(5);
        Assert.Empty(Apply(RoomWithMessage("!r1", BridgeNetwork.WhatsApp, NowMs)).Notified);

        _now = _now.AddSeconds(200);
        Assert.Equal(new[] { "!r1" }, Apply(RoomWithMessage("!r1", BridgeNetwork.WhatsApp, NowMs)).Notified);
        Assert.Equal(new[] { "!r4" }, Apply(RoomWithMessage("!r4", BridgeNetwork.Matrix, NowMs)).Notified);
    }

    [Fact]
    public void ApplySyncResult_CollapsesMoreThanThreeNotificationsIntoOneSummary()
    {
        Apply(RoomWithMessage("!seed", BridgeNetwork.Matrix, NowMs));

        var (notified, collapsed) = Apply(
            RoomWithMessage("!b1", BridgeNetwork.Matrix, NowMs),
            RoomWithMessage("!b2", BridgeNetwork.Matrix, NowMs),
            RoomWithMessage("!b3", BridgeNetwork.Matrix, NowMs),
            RoomWithMessage("!b4", BridgeNetwork.Matrix, NowMs));

        Assert.Empty(notified);
        Assert.Equal(new[] { 4 }, collapsed);

        var (threeNotified, threeCollapsed) = Apply(
            RoomWithMessage("!b1", BridgeNetwork.Matrix, NowMs + 1),
            RoomWithMessage("!b2", BridgeNetwork.Matrix, NowMs + 1),
            RoomWithMessage("!b3", BridgeNetwork.Matrix, NowMs + 1));

        Assert.Equal(3, threeNotified.Count);
        Assert.Empty(threeCollapsed);
    }

    [Fact]
    public async Task ApplySyncResult_SuppressesOpenRoom()
    {
        Apply(RoomWithMessage("!open", BridgeNetwork.Matrix, NowMs));
        await _viewModel.SelectRoomAsync(_viewModel.FilteredRooms.Single(r => r.Id == "!open"));

        Assert.Empty(Apply(RoomWithMessage("!open", BridgeNetwork.Matrix, NowMs + 1)).Notified);
        Assert.Equal(new[] { "!other" }, Apply(RoomWithMessage("!other", BridgeNetwork.Matrix, NowMs + 2)).Notified);
    }

    [Fact]
    public void ApplySyncResult_SuppressesLowPriorityRoom()
    {
        Apply(RoomWithMessage("!seed", BridgeNetwork.Matrix, NowMs));

        Assert.Empty(Apply(RoomWithMessage("!archived", BridgeNetwork.Matrix, NowMs, isLowPriority: true)).Notified);
    }

    [Fact]
    public void ApplySyncResult_KeepsLowPriorityWhenDeltaHasNoRoomTags()
    {
        Apply(RoomWithMessage("!archived", BridgeNetwork.Matrix, NowMs - 1000, isLowPriority: true));

        var delta = Apply(RoomWithMessage("!archived", BridgeNetwork.Matrix, NowMs, hasRoomTags: false));

        Assert.Empty(delta.Notified);
        Assert.DoesNotContain(_viewModel.FilteredRooms, room => room.Id == "!archived");
        _viewModel.SelectedTab = InboxTab.Archive;
        Assert.Contains(_viewModel.FilteredRooms, room => room.Id == "!archived" && room.IsLowPriority);
    }

    [Fact]
    public void ApplySyncResult_ClearsLowPriorityWhenRoomTagsArriveWithoutIt()
    {
        Apply(RoomWithMessage("!archived", BridgeNetwork.Matrix, NowMs - 1000, isLowPriority: true));

        var delta = Apply(RoomWithMessage("!archived", BridgeNetwork.Matrix, NowMs, hasRoomTags: true));

        Assert.Equal(new[] { "!archived" }, delta.Notified);
        Assert.Contains(_viewModel.FilteredRooms, room => room.Id == "!archived" && !room.IsLowPriority);
    }
}
