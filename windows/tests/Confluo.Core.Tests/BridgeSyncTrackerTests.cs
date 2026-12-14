using Confluo.Core.Models;
using Confluo.Core.Notifications;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class BridgeSyncTrackerTests
{
    private static readonly IReadOnlySet<BridgeNetwork> NoDisconnectedNetworks = new HashSet<BridgeNetwork>();

    private DateTimeOffset _now = DateTimeOffset.FromUnixTimeMilliseconds(1_800_000_000_000);

    private BridgeSyncTracker CreateTracker() => new(() => _now);

    private void Advance(int seconds) => _now = _now.AddSeconds(seconds);

    private static int NoChats(BridgeNetwork network) => 0;

    private static int SomeChats(BridgeNetwork network) => 5;

    [Fact]
    public void MarkSyncing_IgnoresPlainMatrix()
    {
        var tracker = CreateTracker();

        tracker.MarkSyncing(BridgeNetwork.Matrix);

        Assert.False(tracker.IsSyncing(BridgeNetwork.Matrix, NoChats));
    }

    [Fact]
    public void MarkSyncing_StaysActiveForMinActiveWindow()
    {
        var tracker = CreateTracker();
        tracker.MarkSyncing(BridgeNetwork.WhatsApp);

        Advance(19);
        Assert.True(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));

        Advance(1);
        Assert.False(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));
    }

    [Fact]
    public void MarkSyncing_WaitsUpToInitialWaitWhileNetworkHasNoChats()
    {
        var tracker = CreateTracker();
        tracker.MarkSyncing(BridgeNetwork.WhatsApp);

        Advance(89);
        Assert.True(tracker.IsSyncing(BridgeNetwork.WhatsApp, NoChats));

        Advance(1);
        Assert.False(tracker.IsSyncing(BridgeNetwork.WhatsApp, NoChats));
    }

    [Fact]
    public void RecordNewRooms_StartsWindowForTwoNewRoomsInOneBatch()
    {
        var tracker = CreateTracker();

        tracker.RecordNewRooms(new Dictionary<BridgeNetwork, int> { [BridgeNetwork.WhatsApp] = 1 }, NoDisconnectedNetworks);
        Assert.False(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));

        Advance(11);
        tracker.RecordNewRooms(new Dictionary<BridgeNetwork, int> { [BridgeNetwork.WhatsApp] = 2 }, NoDisconnectedNetworks);
        Assert.True(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));
    }

    [Fact]
    public void RecordNewRooms_StartsWindowWhenSingleRoomsPairWithinTenSeconds()
    {
        var tracker = CreateTracker();
        var oneNewRoom = new Dictionary<BridgeNetwork, int> { [BridgeNetwork.Telegram] = 1 };

        tracker.RecordNewRooms(oneNewRoom, NoDisconnectedNetworks);
        Advance(9);
        tracker.RecordNewRooms(oneNewRoom, NoDisconnectedNetworks);

        Assert.True(tracker.IsSyncing(BridgeNetwork.Telegram, SomeChats));
    }

    [Fact]
    public void RecordNewRooms_QuietPeriodExtendsWindowUntilMaxWindow()
    {
        var tracker = CreateTracker();
        var oneNewRoom = new Dictionary<BridgeNetwork, int> { [BridgeNetwork.WhatsApp] = 1 };
        tracker.MarkSyncing(BridgeNetwork.WhatsApp);

        for (var elapsed = 0; elapsed < 170; elapsed += 10)
        {
            Advance(10);
            tracker.RecordNewRooms(oneNewRoom, NoDisconnectedNetworks);
        }

        Assert.True(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));
        Advance(10);
        Assert.False(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));
    }

    [Fact]
    public void RecordNewRooms_StopsAfterQuietPeriodPastMinActive()
    {
        var tracker = CreateTracker();
        tracker.MarkSyncing(BridgeNetwork.WhatsApp);
        Advance(15);
        tracker.RecordNewRooms(new Dictionary<BridgeNetwork, int> { [BridgeNetwork.WhatsApp] = 1 }, NoDisconnectedNetworks);

        Advance(11);
        Assert.True(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));

        Advance(1);
        Assert.False(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));
    }

    [Fact]
    public void RecordNewRooms_IgnoresDisconnectedNetworks()
    {
        var tracker = CreateTracker();
        var disconnected = new HashSet<BridgeNetwork> { BridgeNetwork.WhatsApp };

        tracker.RecordNewRooms(new Dictionary<BridgeNetwork, int> { [BridgeNetwork.WhatsApp] = 5 }, disconnected);

        Assert.False(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));
    }

    [Fact]
    public void ForgetAndClear_EndSyncWindows()
    {
        var tracker = CreateTracker();
        tracker.MarkSyncing(BridgeNetwork.WhatsApp);
        tracker.MarkSyncing(BridgeNetwork.Telegram);

        tracker.Forget(BridgeNetwork.WhatsApp);
        Assert.False(tracker.IsSyncing(BridgeNetwork.WhatsApp, SomeChats));
        Assert.True(tracker.IsSyncing(BridgeNetwork.Telegram, SomeChats));

        tracker.Clear();
        Assert.False(tracker.IsSyncing(BridgeNetwork.Telegram, SomeChats));
    }

    [Fact]
    public void IsBurst_FlagsNewRoomsArrivingTogether()
    {
        var tracker = CreateTracker();

        Assert.True(tracker.IsBurst(BridgeNetwork.WhatsApp, SomeChats, isNewRoom: true, newRoomsInBatch: 2));
        Assert.False(tracker.IsBurst(BridgeNetwork.WhatsApp, SomeChats, isNewRoom: false, newRoomsInBatch: 2));
        Assert.False(tracker.IsBurst(BridgeNetwork.WhatsApp, SomeChats, isNewRoom: true, newRoomsInBatch: 1));
    }
}
