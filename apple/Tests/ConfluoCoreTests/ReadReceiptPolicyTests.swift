import XCTest
@testable import ConfluoCore

final class ReadReceiptPolicyTests: XCTestCase {
    func testFiltersSelfAndControlBots() {
        XCTAssertFalse(ReadReceiptPolicy.isExternalReader("@me:ex", selfUserId: "@me:ex"))
        XCTAssertFalse(ReadReceiptPolicy.isExternalReader("@whatsappbot:ex", selfUserId: "@me:ex"))
        XCTAssertFalse(ReadReceiptPolicy.isExternalReader("@confluo_ai:ex", selfUserId: "@me:ex"))
        XCTAssertTrue(ReadReceiptPolicy.isExternalReader("@alice:ex", selfUserId: "@me:ex"))
        XCTAssertTrue(ReadReceiptPolicy.isExternalReader("@whatsapp_393331234567:ex", selfUserId: "@me:ex"))
    }

    func testExtractsReadReceiptsFromEphemeralEvents() {
        let events: [[String: Any]] = [[
            "type": "m.receipt",
            "content": [
                "$ev1": ["m.read": ["@me:ex": ["ts": 10], "@telegrambot:ex": ["ts": 11]]],
                "$ev2": ["m.read": ["@alice:ex": ["ts": 12]]],
            ],
        ]]
        let ids = ReadReceiptPolicy.extractReadReceiptEventIds(from: events, selfUserId: "@me:ex")
        XCTAssertEqual(ids, ["$ev2"])
    }

    func testPropagatesReadStatusBackwardToOwnSentMessages() {
        let messages = [
            ChatMessage(id: "$1", eventId: "$1", senderId: "@me:ex", senderName: "Me", isOwn: true, timestampMs: 1, body: "a", kind: .text),
            ChatMessage(id: "$2", eventId: "$2", senderId: "@alice:ex", senderName: "Alice", isOwn: false, timestampMs: 2, body: "b", kind: .text),
            ChatMessage(id: "$3", eventId: "$3", senderId: "@me:ex", senderName: "Me", isOwn: true, timestampMs: 3, body: "c", kind: .text),
        ]
        let updated = ReadReceiptPolicy.applyReadReceipts(to: messages, readEventIds: ["$2"])
        XCTAssertTrue(updated[0].isReadByOthers)
        XCTAssertFalse(updated[1].isReadByOthers)
        XCTAssertFalse(updated[2].isReadByOthers)
    }
}
