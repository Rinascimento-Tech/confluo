using Confluo.Core.Models;

namespace Confluo.Core.Notifications;

/// <summary>
/// Tracks bridge networks that are backfilling chats (just linked, manually re-synced or
/// creating many rooms at once) so their messages do not fire a notification storm.
/// </summary>
public sealed class BridgeSyncTracker
{
    public static readonly TimeSpan InitialWait = TimeSpan.FromSeconds(90);
    public static readonly TimeSpan MinActive = TimeSpan.FromSeconds(20);
    public static readonly TimeSpan QuietAfterNewRoom = TimeSpan.FromSeconds(12);
    public static readonly TimeSpan MaxWindow = TimeSpan.FromSeconds(180);
    public static readonly TimeSpan BurstPairWindow = TimeSpan.FromSeconds(10);

    private readonly Func<DateTimeOffset> _clock;
    private readonly Dictionary<BridgeNetwork, DateTimeOffset> _syncStartedAt = new();
    private readonly Dictionary<BridgeNetwork, DateTimeOffset> _lastNewRoomAt = new();

    public BridgeSyncTracker(Func<DateTimeOffset>? clock = null)
    {
        _clock = clock ?? (() => DateTimeOffset.UtcNow);
    }

    public void MarkSyncing(BridgeNetwork network)
    {
        if (network == BridgeNetwork.Matrix)
        {
            return;
        }

        _syncStartedAt[network] = _clock();
        _lastNewRoomAt.Remove(network);
    }

    public void Forget(BridgeNetwork network)
    {
        _syncStartedAt.Remove(network);
        _lastNewRoomAt.Remove(network);
    }

    public void Clear()
    {
        _syncStartedAt.Clear();
        _lastNewRoomAt.Clear();
    }

    public void RecordNewRooms(
        IReadOnlyDictionary<BridgeNetwork, int> newRoomsByNetwork,
        IReadOnlySet<BridgeNetwork> disconnectedNetworks)
    {
        var now = _clock();
        foreach (var (network, count) in newRoomsByNetwork)
        {
            if (disconnectedNetworks.Contains(network))
            {
                continue;
            }

            var pairsWithPreviousRoom = _lastNewRoomAt.TryGetValue(network, out var previous) &&
                now - previous < BurstPairWindow;
            var isWindowActive = _syncStartedAt.TryGetValue(network, out var started) &&
                now - started < MaxWindow;
            if ((count >= 2 || pairsWithPreviousRoom) && !isWindowActive)
            {
                _syncStartedAt[network] = now;
            }

            _lastNewRoomAt[network] = now;
        }
    }

    public bool IsSyncing(BridgeNetwork network, Func<BridgeNetwork, int> networkChatCount)
    {
        if (!_syncStartedAt.TryGetValue(network, out var started))
        {
            return false;
        }

        var now = _clock();
        var elapsed = now - started;
        if (elapsed >= MaxWindow)
        {
            return false;
        }

        if (_lastNewRoomAt.TryGetValue(network, out var lastNewRoom) && lastNewRoom >= started)
        {
            return now - lastNewRoom < QuietAfterNewRoom || elapsed < MinActive;
        }

        return elapsed < MinActive || (networkChatCount(network) == 0 && elapsed < InitialWait);
    }

    public bool IsBurst(
        BridgeNetwork network,
        Func<BridgeNetwork, int> networkChatCount,
        bool isNewRoom,
        int newRoomsInBatch) =>
        IsSyncing(network, networkChatCount) || (isNewRoom && newRoomsInBatch >= 2);
}
