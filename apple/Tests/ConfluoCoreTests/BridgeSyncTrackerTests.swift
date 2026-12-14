import XCTest
@testable import ConfluoCore

final class BridgeSyncTrackerTests: XCTestCase {
    private var now = Date(timeIntervalSince1970: 1_800_000_000)

    private func makeTracker() -> BridgeSyncTracker {
        BridgeSyncTracker(clock: { [unowned self] in self.now })
    }

    private func advance(_ seconds: TimeInterval) {
        now = now.addingTimeInterval(seconds)
    }

    private let noChats: (BridgeNetwork) -> Int = { _ in 0 }
    private let someChats: (BridgeNetwork) -> Int = { _ in 5 }

    func testMarkSyncingIgnoresPlainMatrix() {
        let tracker = makeTracker()

        tracker.markSyncing(.matrix)

        XCTAssertFalse(tracker.isSyncing(.matrix, networkChatCount: noChats))
    }

    func testMarkSyncingStaysActiveForMinActiveWindow() {
        let tracker = makeTracker()
        tracker.markSyncing(.whatsapp)

        advance(19)
        XCTAssertTrue(tracker.isSyncing(.whatsapp, networkChatCount: someChats))

        advance(1)
        XCTAssertFalse(tracker.isSyncing(.whatsapp, networkChatCount: someChats))
    }

    func testMarkSyncingWaitsUpToInitialWaitWhileNetworkHasNoChats() {
        let tracker = makeTracker()
        tracker.markSyncing(.whatsapp)

        advance(89)
        XCTAssertTrue(tracker.isSyncing(.whatsapp, networkChatCount: noChats))

        advance(1)
        XCTAssertFalse(tracker.isSyncing(.whatsapp, networkChatCount: noChats))
    }

    func testRecordNewRoomsStartsWindowForTwoNewRoomsInOneBatch() {
        let tracker = makeTracker()

        tracker.recordNewRooms([.whatsapp: 1], disconnectedNetworks: [])
        XCTAssertFalse(tracker.isSyncing(.whatsapp, networkChatCount: someChats))

        advance(11)
        tracker.recordNewRooms([.whatsapp: 2], disconnectedNetworks: [])
        XCTAssertTrue(tracker.isSyncing(.whatsapp, networkChatCount: someChats))
    }

    func testRecordNewRoomsStartsWindowWhenSingleRoomsPairWithinTenSeconds() {
        let tracker = makeTracker()

        tracker.recordNewRooms([.telegram: 1], disconnectedNetworks: [])
        advance(9)
        tracker.recordNewRooms([.telegram: 1], disconnectedNetworks: [])

        XCTAssertTrue(tracker.isSyncing(.telegram, networkChatCount: someChats))
    }

    func testRecordNewRoomsQuietPeriodExtendsWindowUntilMaxWindow() {
        let tracker = makeTracker()
        tracker.markSyncing(.whatsapp)

        for _ in stride(from: 0, to: 170, by: 10) {
            advance(10)
            tracker.recordNewRooms([.whatsapp: 1], disconnectedNetworks: [])
        }

        XCTAssertTrue(tracker.isSyncing(.whatsapp, networkChatCount: someChats))
        advance(10)
        XCTAssertFalse(tracker.isSyncing(.whatsapp, networkChatCount: someChats))
    }

    func testRecordNewRoomsStopsAfterQuietPeriodPastMinActive() {
        let tracker = makeTracker()
        tracker.markSyncing(.whatsapp)
        advance(15)
        tracker.recordNewRooms([.whatsapp: 1], disconnectedNetworks: [])

        advance(11)
        XCTAssertTrue(tracker.isSyncing(.whatsapp, networkChatCount: someChats))

        advance(1)
        XCTAssertFalse(tracker.isSyncing(.whatsapp, networkChatCount: someChats))
    }

    func testRecordNewRoomsIgnoresDisconnectedNetworks() {
        let tracker = makeTracker()

        tracker.recordNewRooms([.whatsapp: 5], disconnectedNetworks: [.whatsapp])

        XCTAssertFalse(tracker.isSyncing(.whatsapp, networkChatCount: someChats))
    }

    func testForgetAndClearEndSyncWindows() {
        let tracker = makeTracker()
        tracker.markSyncing(.whatsapp)
        tracker.markSyncing(.telegram)

        tracker.forget(.whatsapp)
        XCTAssertFalse(tracker.isSyncing(.whatsapp, networkChatCount: someChats))
        XCTAssertTrue(tracker.isSyncing(.telegram, networkChatCount: someChats))

        tracker.clear()
        XCTAssertFalse(tracker.isSyncing(.telegram, networkChatCount: someChats))
    }

    func testIsBurstFlagsNewRoomsArrivingTogether() {
        let tracker = makeTracker()

        XCTAssertTrue(tracker.isBurst(.whatsapp, networkChatCount: someChats, isNewRoom: true, newRoomsInBatch: 2))
        XCTAssertFalse(tracker.isBurst(.whatsapp, networkChatCount: someChats, isNewRoom: false, newRoomsInBatch: 2))
        XCTAssertFalse(tracker.isBurst(.whatsapp, networkChatCount: someChats, isNewRoom: true, newRoomsInBatch: 1))
    }
}
