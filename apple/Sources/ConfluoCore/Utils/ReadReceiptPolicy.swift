import Foundation

public struct ReadReceiptEntry: Hashable, Sendable {
    public let eventId: String
    public let readerUserId: String

    public init(eventId: String, readerUserId: String) {
        self.eventId = eventId
        self.readerUserId = readerUserId
    }
}

public enum ReadReceiptPolicy {
    private static let knownControlBots: Set<String> = [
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
    ]

    public static func isControlBotUserId(_ userId: String) -> Bool {
        let trimmed = userId.hasPrefix("@") ? String(userId.dropFirst()) : userId
        let localpart = trimmed.split(separator: ":").first.map { String($0).lowercased() } ?? ""
        guard !localpart.isEmpty else { return false }
        return knownControlBots.contains(localpart) || localpart.hasSuffix("bot")
    }

    public static func isExternalReader(_ userId: String, selfUserId: String) -> Bool {
        guard !userId.isEmpty, userId != selfUserId else { return false }
        return !isControlBotUserId(userId)
    }

    public static func extractReadReceiptEntries(
        from ephemeralEvents: [[String: Any]],
        selfUserId: String
    ) -> [ReadReceiptEntry] {
        var result: [ReadReceiptEntry] = []
        for event in ephemeralEvents where (event["type"] as? String) == "m.receipt" {
            guard let content = event["content"] as? [String: Any] else { continue }
            for (eventId, rawReceiptTypes) in content {
                guard let receiptTypes = rawReceiptTypes as? [String: Any],
                      let mRead = receiptTypes["m.read"] as? [String: Any] else {
                    continue
                }
                for reader in mRead.keys where isExternalReader(reader, selfUserId: selfUserId) {
                    result.append(ReadReceiptEntry(eventId: eventId, readerUserId: reader))
                }
            }
        }
        return result
    }

    public static func extractReadReceiptEventIds(
        from ephemeralEvents: [[String: Any]],
        selfUserId: String
    ) -> [String] {
        extractReadReceiptEntries(from: ephemeralEvents, selfUserId: selfUserId).map(\.eventId)
    }

    public static func applyReadReceipts(
        to messages: [ChatMessage],
        readEventIds: Set<String>
    ) -> [ChatMessage] {
        guard !messages.isEmpty, !readEventIds.isEmpty else { return messages }
        guard let watermark = messages.lastIndex(where: { msg in
            msg.isReadByOthers || (msg.eventId.map { readEventIds.contains($0) } ?? false)
        }) else {
            return messages
        }

        var updated = messages
        for idx in 0...watermark {
            if updated[idx].isOwn && updated[idx].sendStatus == .sent {
                updated[idx].isReadByOthers = true
            }
        }
        return updated
    }
}
