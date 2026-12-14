import Foundation

/// Decides which incoming messages may raise a local notification during live sync.
public enum NotificationPolicy {
    public static let maxMessageAgeMs: Int64 = 5 * 60 * 1000
    public static let batchCollapseThreshold = 3
    public static let batchNotificationIdentifier = "confluo-batch"
    public static let batchSummaryTitle = "Confluo"

    public static func isStaleBackfill(timestampMs: Int64, now: Date) -> Bool {
        timestampMs > 0 && unixMilliseconds(now) - timestampMs > maxMessageAgeMs
    }

    public static func shouldNotify(
        room: ChatRoomSummary,
        message: ChatMessage,
        openRoomId: String?,
        isBridgeBurst: Bool,
        now: Date
    ) -> Bool {
        !message.isOwn
            && room.isConversation
            && !room.isLowPriority
            && room.id != openRoomId
            && !isBridgeBurst
            && !isStaleBackfill(timestampMs: message.timestampMs, now: now)
    }

    public static func shouldCollapse(notificationCount: Int) -> Bool {
        notificationCount > batchCollapseThreshold
    }

    public static func batchSummaryBody(messageCount: Int) -> String {
        "\(messageCount) nuovi messaggi non letti"
    }

    public static func isNewBridgeConversation(_ room: ChatRoomSummary, isNewRoom: Bool) -> Bool {
        isNewRoom && room.isConversation && room.network != .matrix
    }

    private static func unixMilliseconds(_ date: Date) -> Int64 {
        Int64(date.timeIntervalSince1970 * 1000)
    }
}

struct NotificationCandidate {
    let room: ChatRoomSummary
    let isNewRoom: Bool
    let messages: [ChatMessage]
}
