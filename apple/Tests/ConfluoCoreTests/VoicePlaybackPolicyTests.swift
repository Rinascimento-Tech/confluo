import XCTest
@testable import ConfluoCore

final class VoicePlaybackPolicyTests: XCTestCase {
    func testSpeedCyclesAndLabels() {
        XCTAssertEqual(VoicePlaybackSpeed.x1.next(), .x1_5)
        XCTAssertEqual(VoicePlaybackSpeed.x1_5.next(), .x2)
        XCTAssertEqual(VoicePlaybackSpeed.x2.next(), .x1)
        XCTAssertEqual(VoicePlaybackSpeed.x1_5.label, "1.5x")
        XCTAssertEqual(VoicePlaybackSpeed.x2.rate, 2.0)
    }

    func testFormatDurationAndProgress() {
        XCTAssertEqual(VoicePlaybackPolicy.formatDuration(-5), "0:00")
        XCTAssertEqual(VoicePlaybackPolicy.formatDuration(.nan), "0:00")
        XCTAssertEqual(VoicePlaybackPolicy.formatDuration(9.9), "0:09")
        XCTAssertEqual(VoicePlaybackPolicy.formatDuration(125), "2:05")
        XCTAssertEqual(VoicePlaybackPolicy.formatDuration(3665), "1:01:05")
        XCTAssertEqual(VoicePlaybackPolicy.progressFraction(position: 5, duration: 0), 0)
        XCTAssertEqual(VoicePlaybackPolicy.progressFraction(position: 5, duration: 10), 0.5, accuracy: 0.001)
        XCTAssertEqual(VoicePlaybackPolicy.progressFraction(position: 20, duration: 10), 1.0, accuracy: 0.001)
    }

    @MainActor
    func testCoordinatorPausesPreviousAndTracksListened() {
        let coordinator = ActiveVoicePlaybackCoordinator()
        var firstPaused = false
        coordinator.requestFocus(id: "a") { firstPaused = true }
        coordinator.requestFocus(id: "b") {}
        XCTAssertTrue(firstPaused)

        XCTAssertFalse(coordinator.isListened(id: "a"))
        coordinator.markListened(id: "a")
        XCTAssertTrue(coordinator.isListened(id: "a"))
    }
}
