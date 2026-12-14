import XCTest
@testable import ConfluoCore

final class NotificationPolicyTests: XCTestCase {
    private let now = Date(timeIntervalSince1970: 1_800_000_000)
    private let nowMs: Int64 = 1_800_000_000_000

    private func room(
        _ id: String,
        network: BridgeNetwork = .matrix,
        isLowPriority: Bool = false,
        isBotRoom: Bool = false,
        isWhatsAppStatus: Bool = false
    ) -> ChatRoomSummary {
        ChatRoomSummary(
            id: id,
            displayName: id,
            lastMessage: "Ciao!",
            lastTimestampMs: nowMs,
            unreadCount: 1,
            isEncrypted: false,
            isDirect: true,
            isPinned: false,
            isLowPriority: isLowPriority,
            network: network,
            isBridgeBotRoom: isBotRoom,
            isWhatsAppStatus: isWhatsAppStatus
        )
    }

    private func message(timestampMs: Int64, isOwn: Bool = false) -> ChatMessage {
        ChatMessage(
            id: "m1",
            eventId: "$m1",
            senderId: "@alice:example.org",
            senderName: "Alice",
            isOwn: isOwn,
            timestampMs: timestampMs,
            body: "Ciao!",
            kind: .text
        )
    }

    private func shouldNotify(
        _ room: ChatRoomSummary,
        _ message: ChatMessage,
        openRoomId: String? = nil,
        isBridgeBurst: Bool = false
    ) -> Bool {
        NotificationPolicy.shouldNotify(
            room: room,
            message: message,
            openRoomId: openRoomId,
            isBridgeBurst: isBridgeBurst,
            now: now
        )
    }

    func testIsStaleBackfillOnlyForMessagesOlderThanFiveMinutes() {
        XCTAssertTrue(NotificationPolicy.isStaleBackfill(timestampMs: nowMs - 10 * 60 * 1000, now: now))
        XCTAssertFalse(NotificationPolicy.isStaleBackfill(timestampMs: nowMs - 5 * 60 * 1000, now: now))
        XCTAssertFalse(NotificationPolicy.isStaleBackfill(timestampMs: nowMs - 60 * 1000, now: now))
        XCTAssertFalse(NotificationPolicy.isStaleBackfill(timestampMs: 0, now: now))
    }

    func testShouldNotifyAllowsLiveMessageInSettledRoom() {
        XCTAssertTrue(shouldNotify(room("!r1"), message(timestampMs: nowMs), openRoomId: "!other"))
    }

    func testShouldNotifySuppressesOpenRoom() {
        XCTAssertFalse(shouldNotify(room("!r1"), message(timestampMs: nowMs), openRoomId: "!r1"))
    }

    func testShouldNotifySuppressesLowPriorityRoom() {
        XCTAssertFalse(shouldNotify(room("!r1", isLowPriority: true), message(timestampMs: nowMs)))
    }

    func testShouldNotifySuppressesStaleBackfill() {
        let staleMessage = message(timestampMs: nowMs - 10 * 60 * 1000)

        XCTAssertFalse(shouldNotify(room("!r1", network: .telegram), staleMessage))
    }

    func testShouldNotifySuppressesBridgeBurst() {
        XCTAssertFalse(shouldNotify(room("!r1", network: .whatsapp), message(timestampMs: nowMs), isBridgeBurst: true))
    }

    func testShouldNotifySuppressesOwnMessagesAndNonConversations() {
        XCTAssertFalse(shouldNotify(room("!r1"), message(timestampMs: nowMs, isOwn: true)))
        XCTAssertFalse(shouldNotify(room("!bot", isBotRoom: true), message(timestampMs: nowMs)))
        XCTAssertFalse(shouldNotify(room("!st", isWhatsAppStatus: true), message(timestampMs: nowMs)))
    }

    func testShouldCollapseOnlyAboveThreeNotifications() {
        XCTAssertFalse(NotificationPolicy.shouldCollapse(notificationCount: 3))
        XCTAssertTrue(NotificationPolicy.shouldCollapse(notificationCount: 4))
        XCTAssertEqual(NotificationPolicy.batchSummaryBody(messageCount: 4), "4 nuovi messaggi non letti")
    }

    func testIsNewBridgeConversationCountsOnlyNewBridgedConversations() {
        XCTAssertTrue(NotificationPolicy.isNewBridgeConversation(room("!wa1", network: .whatsapp), isNewRoom: true))
        XCTAssertFalse(NotificationPolicy.isNewBridgeConversation(room("!wa1", network: .whatsapp), isNewRoom: false))
        XCTAssertFalse(NotificationPolicy.isNewBridgeConversation(
            room("!wabot", network: .whatsapp, isBotRoom: true),
            isNewRoom: true
        ))
        XCTAssertFalse(NotificationPolicy.isNewBridgeConversation(
            room("!wastatus", network: .whatsapp, isWhatsAppStatus: true),
            isNewRoom: true
        ))
        XCTAssertFalse(NotificationPolicy.isNewBridgeConversation(room("!mx1"), isNewRoom: true))
    }
}
