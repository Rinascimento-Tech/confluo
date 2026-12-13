using Confluo.Core.Models;

namespace Confluo.Core.Notifications;

/// <summary>
/// Decides which incoming messages may raise a desktop notification during live sync.
/// </summary>
public static class NotificationPolicy
{
    public static readonly TimeSpan MaxMessageAge = TimeSpan.FromMinutes(5);
    public const int BatchCollapseThreshold = 3;
    public const string BatchNotificationGroup = "confluo-batch";
    public const string BatchSummaryTitle = "Confluo";

    public static bool IsStaleBackfill(long timestampMs, DateTimeOffset now) =>
        timestampMs > 0 &&
        now.ToUnixTimeMilliseconds() - timestampMs > (long)MaxMessageAge.TotalMilliseconds;

    public static bool ShouldNotify(
        ChatRoomSummary room,
        ChatMessage message,
        string? openRoomId,
        bool isBridgeBurst,
        DateTimeOffset now) =>
        !message.IsOwn &&
        room.IsConversation &&
        !room.IsLowPriority &&
        room.Id != openRoomId &&
        !isBridgeBurst &&
        !IsStaleBackfill(message.TimestampMs, now);

    public static bool ShouldCollapse(int notificationCount) =>
        notificationCount > BatchCollapseThreshold;

    public static string BatchSummaryBody(int messageCount) =>
        $"{messageCount} nuovi messaggi non letti";

    public static Dictionary<BridgeNetwork, int> CountNewBridgeRooms(
        IEnumerable<ChatRoomSummary> incomingRooms,
        Func<string, bool> isKnownRoom)
    {
        var counts = new Dictionary<BridgeNetwork, int>();
        foreach (var room in incomingRooms.Where(r => IsNewBridgeConversation(r, isKnownRoom)))
        {
            counts[room.Network] = counts.GetValueOrDefault(room.Network) + 1;
        }

        return counts;
    }

    private static bool IsNewBridgeConversation(ChatRoomSummary room, Func<string, bool> isKnownRoom) =>
        !isKnownRoom(room.Id) && room.IsConversation && room.Network != BridgeNetwork.Matrix;
}
