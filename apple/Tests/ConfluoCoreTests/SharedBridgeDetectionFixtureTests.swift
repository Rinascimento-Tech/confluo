import Foundation
import XCTest
@testable import ConfluoCore

final class SharedBridgeDetectionFixtureTests: XCTestCase {
    private struct FixtureBundle: Decodable {
        let network_detection: [NetworkCase]
        let bot_rooms: [BotRoomCase]
        let whatsapp_status: [WhatsAppStatusCase]
    }

    private struct NetworkCase: Decodable {
        let name: String
        let display_name: String?
        let topic: String?
        let canonical_alias: String?
        let member_user_ids: [String]
        let expected_network: String
    }

    private struct BotRoomCase: Decodable {
        let name: String
        let display_name: String?
        let member_user_ids: [String]
        let last_message: String?
        let is_direct: Bool
        let joined_members_count: Int?
        let expected_is_bot_room: Bool
    }

    private struct WhatsAppStatusCase: Decodable {
        let name: String
        let display_name: String?
        let topic: String?
        let canonical_alias: String?
        let expected_is_whatsapp_status: Bool
    }

    private func fixtureURL() throws -> URL {
        var dir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        for _ in 0..<8 {
            let candidate = dir.appendingPathComponent("shared/test-fixtures/bridge_detection.json")
            if FileManager.default.fileExists(atPath: candidate.path) {
                return candidate
            }
            dir.deleteLastPathComponent()
        }
        throw NSError(domain: "SharedFixture", code: 1, userInfo: [NSLocalizedDescriptionKey: "Fixture not found"])
    }

    func testSharedBridgeDetectionFixtures() throws {
        let data = try Data(contentsOf: fixtureURL())
        let bundle = try JSONDecoder().decode(FixtureBundle.self, from: data)

        for tc in bundle.network_detection {
            let actual = BridgeNetworkDetector.detectNetwork(
                displayName: tc.display_name,
                topic: tc.topic,
                canonicalAlias: tc.canonical_alias,
                memberUserIds: tc.member_user_ids
            )
            XCTAssertEqual(actual.rawValue, tc.expected_network, "network_detection:\(tc.name)")
        }

        for tc in bundle.bot_rooms {
            let actual = BridgeNetworkDetector.isBridgeBotRoom(
                displayName: tc.display_name,
                memberUserIds: tc.member_user_ids,
                lastMessage: tc.last_message,
                isDirect: tc.is_direct,
                joinedMembersCount: tc.joined_members_count
            )
            XCTAssertEqual(actual, tc.expected_is_bot_room, "bot_rooms:\(tc.name)")
        }

        for tc in bundle.whatsapp_status {
            let actual = BridgeNetworkDetector.isWhatsAppStatusRoom(
                rawName: tc.display_name,
                topic: tc.topic,
                canonicalAlias: tc.canonical_alias
            )
            XCTAssertEqual(actual, tc.expected_is_whatsapp_status, "whatsapp_status:\(tc.name)")
        }
    }
}
