import XCTest
@testable import ConfluoCore

@MainActor
final class ConfluoStoreNotificationTests: XCTestCase {
    private var now = Date(timeIntervalSince1970: 1_800_000_000)
    private var notifiedRoomIds: [String] = []
    private var collapsedCounts: [Int] = []
    private var batchNumber = 0
    private var messageNumber = 0

    private var nowMs: Int64 { Int64(now.timeIntervalSince1970 * 1000) }

    private func makeStore() -> ConfluoStore {
        let store = ConfluoStore(
            client: MockMatrixSession(),
            credentialStore: InMemoryCredentialStore(),
            clock: { [unowned self] in self.now }
        )
        store.credentials = SessionCredentials(
            homeserverURL: "https://matrix.example.org",
            userId: "@me:example.org",
            accessToken: "tok",
            deviceId: "D1"
        )
        store.notificationsEnabled = true
        store.onNewIncomingMessage = { [unowned self] room, _ in self.notifiedRoomIds.append(room.id) }
        store.onIncomingMessagesCollapsed = { [unowned self] count in self.collapsedCounts.append(count) }
        return store
    }

    private func roomUpdate(
        _ roomId: String,
        contactId: String,
        messageTimestampMs: Int64,
        isLowPriority: Bool? = nil
    ) -> SyncedRoomUpdate {
        messageNumber += 1
        let message = ChatMessage(
            id: "$m\(messageNumber)",
            eventId: "$m\(messageNumber)",
            senderId: contactId,
            senderName: "Contact \(messageNumber)",
            isOwn: false,
            timestampMs: messageTimestampMs,
            body: "Ciao \(messageNumber)",
            kind: .text,
            roomId: roomId
        )
        return SyncedRoomUpdate(
            roomId: roomId,
            name: "Chat \(roomId.dropFirst())",
            isLowPriority: isLowPriority,
            unreadCount: 1,
            joinedMemberCount: 2,
            memberUserIds: ["@me:example.org", contactId],
            timelineMessages: [message]
        )
    }

    private func apply(
        _ store: ConfluoStore,
        _ updates: [SyncedRoomUpdate],
        isInitialSync: Bool = false
    ) -> (notified: [String], collapsed: [Int]) {
        notifiedRoomIds = []
        collapsedCounts = []
        batchNumber += 1
        store.applySyncBatch(SyncBatch(nextBatch: "s\(batchNumber)", joinedRooms: updates), isInitialSync: isInitialSync)
        return (notifiedRoomIds, collapsedCounts)
    }

    func testApplySyncBatchSuppressesInitialSyncStaleBackfillAndBridgeSyncThenNotifiesLiveMessages() {
        let store = makeStore()

        let initial = apply(store, [roomUpdate("!seed", contactId: "@friend:example.org", messageTimestampMs: nowMs)], isInitialSync: true)
        XCTAssertTrue(initial.notified.isEmpty)

        let staleBackfill = apply(store, [
            roomUpdate("!tg1", contactId: "@telegram_1:example.org", messageTimestampMs: nowMs - 10 * 60 * 1000),
        ])
        XCTAssertTrue(staleBackfill.notified.isEmpty)

        let bridgeBurst = apply(store, [
            roomUpdate("!wa1", contactId: "@whatsapp_1:example.org", messageTimestampMs: nowMs),
            roomUpdate("!wa2", contactId: "@whatsapp_2:example.org", messageTimestampMs: nowMs),
        ])
        XCTAssertTrue(bridgeBurst.notified.isEmpty)

        now = now.addingTimeInterval(5)
        let stillSyncing = apply(store, [roomUpdate("!wa1", contactId: "@whatsapp_1:example.org", messageTimestampMs: nowMs)])
        XCTAssertTrue(stillSyncing.notified.isEmpty)

        now = now.addingTimeInterval(200)
        let settled = apply(store, [
            roomUpdate("!wa1", contactId: "@whatsapp_1:example.org", messageTimestampMs: nowMs),
            roomUpdate("!mx1", contactId: "@friend:example.org", messageTimestampMs: nowMs),
        ])
        XCTAssertEqual(settled.notified, ["!wa1", "!mx1"])
        XCTAssertTrue(settled.collapsed.isEmpty)
    }

    func testApplySyncBatchCollapsesMoreThanThreeNotificationsIntoOneSummary() {
        let store = makeStore()
        _ = apply(store, [roomUpdate("!seed", contactId: "@friend:example.org", messageTimestampMs: nowMs)], isInitialSync: true)

        let burst = apply(store, (1...4).map {
            roomUpdate("!mx\($0)", contactId: "@friend\($0):example.org", messageTimestampMs: nowMs)
        })
        XCTAssertTrue(burst.notified.isEmpty)
        XCTAssertEqual(burst.collapsed, [4])

        let small = apply(store, (1...3).map {
            roomUpdate("!mx\($0)", contactId: "@friend\($0):example.org", messageTimestampMs: nowMs)
        })
        XCTAssertEqual(small.notified, ["!mx1", "!mx2", "!mx3"])
        XCTAssertTrue(small.collapsed.isEmpty)
    }

    func testApplySyncBatchSuppressesOpenRoom() {
        let store = makeStore()
        _ = apply(store, [roomUpdate("!seed", contactId: "@friend:example.org", messageTimestampMs: nowMs)], isInitialSync: true)
        store.activeRoomId = "!open"

        let result = apply(store, [
            roomUpdate("!open", contactId: "@friend1:example.org", messageTimestampMs: nowMs),
            roomUpdate("!other", contactId: "@friend2:example.org", messageTimestampMs: nowMs),
        ])

        XCTAssertEqual(result.notified, ["!other"])
    }

    func testApplySyncBatchSuppressesLowPriorityRoom() {
        let store = makeStore()
        _ = apply(store, [roomUpdate("!seed", contactId: "@friend:example.org", messageTimestampMs: nowMs)], isInitialSync: true)

        let result = apply(store, [
            roomUpdate("!archived", contactId: "@friend1:example.org", messageTimestampMs: nowMs, isLowPriority: true),
        ])

        XCTAssertTrue(result.notified.isEmpty)
    }
}
