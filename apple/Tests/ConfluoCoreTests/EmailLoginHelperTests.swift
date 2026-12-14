import XCTest
@testable import ConfluoCore

final class EmailLoginHelperTests: XCTestCase {
    func testValidatesEmailAndPassword() {
        XCTAssertTrue(EmailLoginHelper.isInputValid(email: "user@example.com", password: "secret"))
        XCTAssertFalse(EmailLoginHelper.isInputValid(email: "not-an-email", password: "secret"))
        XCTAssertFalse(EmailLoginHelper.isInputValid(email: "user@localhost", password: "secret"))
        XCTAssertFalse(EmailLoginHelper.isInputValid(email: "user@example.com", password: "   "))
    }

    func testBuildsValidJsonLoginCommand() throws {
        let cmd = EmailLoginHelper.buildLoginCommand(
            email: " user@example.com ",
            password: "p@ss\"w\\rd",
            imapHost: "imap.example.com",
            smtpHost: "smtp.example.com",
            smtpPort: 587
        )
        XCTAssertTrue(cmd.hasPrefix("login "))
        let jsonData = Data(cmd.dropFirst("login ".count).utf8)
        let obj = try XCTUnwrap(JSONSerialization.jsonObject(with: jsonData) as? [String: Any])
        XCTAssertEqual(obj["email"] as? String, "user@example.com")
        XCTAssertEqual(obj["password"] as? String, "p@ss\"w\\rd")
        XCTAssertEqual(obj["imap_host"] as? String, "imap.example.com")
        XCTAssertEqual(obj["smtp_host"] as? String, "smtp.example.com")
        XCTAssertEqual(obj["smtp_port"] as? Int, 587)
    }

    func testDetectsOnlyExplicitEmailLoginFailure() {
        XCTAssertNotNil(EmailLoginHelper.errorMessage(from: "Login email fallito: password errata"))
        XCTAssertNotNil(EmailLoginHelper.errorMessage(from: "  LOGIN EMAIL FALLITO"))
        XCTAssertNil(EmailLoginHelper.errorMessage(from: "Connesso a user@example.com"))
        XCTAssertNil(EmailLoginHelper.errorMessage(from: nil))
    }

    func testEmailNetworkDetectionAndGhostExclusion() {
        XCTAssertEqual(
            BridgeNetworkDetector.detectNetwork(
                displayName: "",
                topic: nil,
                canonicalAlias: nil,
                memberUserIds: ["@email_alice:ex"]
            ),
            .email
        )
        XCTAssertTrue(
            BridgeNetworkDetector.isBridgeBotRoom(
                displayName: nil,
                memberUserIds: ["@me:ex", "@emailbot:ex"],
                lastMessage: nil,
                isDirect: true,
                joinedMembersCount: 2
            )
        )
        let ownGhosts = BridgeNetworkDetector.findOwnBridgeGhostIds([
            .email: [
                ["@email_alice:ex"],
                ["@email_alice:ex", "@email_bob:ex"],
                ["@email_alice:ex", "@email_carol:ex"],
            ],
        ])
        XCTAssertTrue(ownGhosts.isEmpty)
    }
}
