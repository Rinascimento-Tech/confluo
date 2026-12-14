import Foundation

public enum VoicePlaybackSpeed: CaseIterable, Equatable, Sendable {
    case x1
    case x1_5
    case x2

    public var rate: Float {
        switch self {
        case .x1: return 1.0
        case .x1_5: return 1.5
        case .x2: return 2.0
        }
    }

    public var label: String {
        switch self {
        case .x1: return "1x"
        case .x1_5: return "1.5x"
        case .x2: return "2x"
        }
    }

    public func next() -> VoicePlaybackSpeed {
        switch self {
        case .x1: return .x1_5
        case .x1_5: return .x2
        case .x2: return .x1
        }
    }
}

public enum VoicePlaybackPolicy {
    public static func formatDuration(_ seconds: Double) -> String {
        guard seconds.isFinite, seconds > 0 else {
            return "0:00"
        }
        let total = Int(seconds.rounded(.down))
        let hours = total / 3600
        let minutes = (total % 3600) / 60
        let secs = total % 60
        if hours > 0 {
            return String(format: "%d:%02d:%02d", hours, minutes, secs)
        }
        return String(format: "%d:%02d", minutes, secs)
    }

    public static func progressFraction(position: Double, duration: Double) -> Double {
        guard position.isFinite, duration.isFinite, duration > 0 else {
            return 0
        }
        return min(max(position / duration, 0), 1)
    }
}

@MainActor
public final class ActiveVoicePlaybackCoordinator {
    public static let shared = ActiveVoicePlaybackCoordinator()

    private var activeId: String?
    private var pauseActive: (@MainActor () -> Void)?
    private var listenedIds: Set<String> = []

    public init() {}

    public func requestFocus(id: String, onPause: @MainActor @escaping () -> Void) {
        if let current = activeId, current != id {
            pauseActive?()
        }
        activeId = id
        pauseActive = onPause
    }

    public func releaseFocus(id: String) {
        if activeId == id {
            activeId = nil
            pauseActive = nil
        }
    }

    public func markListened(id: String) {
        if !id.isEmpty {
            listenedIds.insert(id)
        }
    }

    public func isListened(id: String) -> Bool {
        listenedIds.contains(id)
    }
}
