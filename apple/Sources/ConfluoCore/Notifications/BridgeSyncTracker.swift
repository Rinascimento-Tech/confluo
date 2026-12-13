import Foundation

/// Tracks bridge networks that are backfilling chats (just linked, manually re-synced or
/// creating many rooms at once) so their messages do not fire a notification storm.
public final class BridgeSyncTracker {
    public static let initialWait: TimeInterval = 90
    public static let minActive: TimeInterval = 20
    public static let quietAfterNewRoom: TimeInterval = 12
    public static let maxWindow: TimeInterval = 180
    public static let burstPairWindow: TimeInterval = 10

    private let clock: () -> Date
    private var syncStartedAt: [BridgeNetwork: Date] = [:]
    private var lastNewRoomAt: [BridgeNetwork: Date] = [:]

    public init(clock: @escaping () -> Date = Date.init) {
        self.clock = clock
    }

    public func markSyncing(_ network: BridgeNetwork) {
        guard network != .matrix else { return }
        syncStartedAt[network] = clock()
        lastNewRoomAt.removeValue(forKey: network)
    }

    public func forget(_ network: BridgeNetwork) {
        syncStartedAt.removeValue(forKey: network)
        lastNewRoomAt.removeValue(forKey: network)
    }

    public func clear() {
        syncStartedAt.removeAll()
        lastNewRoomAt.removeAll()
    }

    public func recordNewRooms(
        _ newRoomsByNetwork: [BridgeNetwork: Int],
        disconnectedNetworks: Set<BridgeNetwork>
    ) {
        let now = clock()
        for (network, count) in newRoomsByNetwork where !disconnectedNetworks.contains(network) {
            let pairsWithPreviousRoom = lastNewRoomAt[network].map {
                now.timeIntervalSince($0) < Self.burstPairWindow
            } ?? false
            let isWindowActive = syncStartedAt[network].map {
                now.timeIntervalSince($0) < Self.maxWindow
            } ?? false
            if (count >= 2 || pairsWithPreviousRoom) && !isWindowActive {
                syncStartedAt[network] = now
            }
            lastNewRoomAt[network] = now
        }
    }

    public func isSyncing(_ network: BridgeNetwork, networkChatCount: (BridgeNetwork) -> Int) -> Bool {
        guard let started = syncStartedAt[network] else { return false }
        let now = clock()
        let elapsed = now.timeIntervalSince(started)
        if elapsed >= Self.maxWindow {
            return false
        }
        if let lastNewRoom = lastNewRoomAt[network], lastNewRoom >= started {
            return now.timeIntervalSince(lastNewRoom) < Self.quietAfterNewRoom || elapsed < Self.minActive
        }
        return elapsed < Self.minActive || (networkChatCount(network) == 0 && elapsed < Self.initialWait)
    }

    public func isBurst(
        _ network: BridgeNetwork,
        networkChatCount: (BridgeNetwork) -> Int,
        isNewRoom: Bool,
        newRoomsInBatch: Int
    ) -> Bool {
        isSyncing(network, networkChatCount: networkChatCount) || (isNewRoom && newRoomsInBatch >= 2)
    }
}
