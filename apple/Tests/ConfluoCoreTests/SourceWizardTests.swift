import XCTest
@testable import ConfluoCore

final class SourceWizardTests: XCTestCase {
    func testExtractsWhatsAppPairingCode() {
        let prompt = SourceWizardParser.parsePrompt(
            network: .whatsapp,
            rawMessage: "Enter pairing code ABCD-1234 on your phone"
        )
        if case .pairingCode(let code, _) = prompt {
            XCTAssertEqual(code, "ABCD-1234")
        } else {
            XCTFail("Expected pairingCode prompt")
        }
    }

    func testClassifiesQRImageMessage() {
        let msg = ChatMessage(
            id: "$qr1",
            senderId: "@whatsappbot:example.com",
            senderName: "WhatsApp",
            isOwn: false,
            timestampMs: 1000,
            body: "Scan QR",
            kind: .image,
            mediaMxcUrl: "mxc://example.com/qr123",
            roomId: "!room:example.com"
        )
        let action = SourceWizardParser.classifyBotMessage(
            network: .whatsapp,
            message: msg,
            lastCommand: "login qr",
            awaitingManagementRoom: false,
            awaitingCancel: false
        )
        XCTAssertEqual(action, .showQR(mxcUrl: "mxc://example.com/qr123"))
    }

    func testClassifiesLoginSuccessWithAccount() {
        let msg = ChatMessage(
            id: "$ok1",
            senderId: "@whatsappbot:example.com",
            senderName: "WhatsApp",
            isOwn: false,
            timestampMs: 1000,
            body: "Successfully logged in as +393331234567!",
            kind: .text,
            roomId: "!room:example.com"
        )
        let action = SourceWizardParser.classifyBotMessage(
            network: .whatsapp,
            message: msg,
            lastCommand: "login qr",
            awaitingManagementRoom: false,
            awaitingCancel: false
        )
        XCTAssertEqual(action, .loginSuccess(accountLabel: "+393331234567"))
    }

    func testComposesPhoneNumber() {
        XCTAssertEqual(SourceWizardParser.composePhoneNumber(dialCode: "+39", rawInput: "333 123 4567"), "+393331234567")
        XCTAssertEqual(SourceWizardParser.composePhoneNumber(dialCode: "+39", rawInput: "+41 79 123"), "+4179123")
    }

    func testBridgeStatusRequiresServerActivation() {
        let unprovisioned = BridgeStatus(
            network: .whatsapp,
            botUserId: "@whatsappbot:example.org",
            roomId: nil,
            isConnected: false,
            isServerProvisioned: false,
            summary: "Non attivo sul server"
        )
        XCTAssertTrue(unprovisioned.requiresServerActivation)

        let provisioned = BridgeStatus(
            network: .whatsapp,
            botUserId: "@whatsappbot:example.org",
            roomId: nil,
            isConnected: false,
            isServerProvisioned: true,
            summary: "Tocca per collegare"
        )
        XCTAssertFalse(provisioned.requiresServerActivation)

        let unknown = BridgeStatus(
            network: .whatsapp,
            botUserId: "@whatsappbot:example.org",
            roomId: nil,
            isConnected: false,
            isServerProvisioned: nil,
            summary: "Tocca per collegare"
        )
        XCTAssertFalse(unknown.requiresServerActivation)

        let connected = BridgeStatus(
            network: .whatsapp,
            botUserId: "@whatsappbot:example.org",
            roomId: "!r:example.org",
            isConnected: true,
            isServerProvisioned: false,
            summary: "Attivo"
        )
        XCTAssertFalse(connected.requiresServerActivation)
    }

    private func classifyLogoutReply(_ body: String, network: BridgeNetwork = .whatsapp) -> SourceWizardReplyAction {
        let msg = ChatMessage(
            id: "$lo1",
            senderId: "@whatsappbot:example.com",
            senderName: "WhatsApp",
            isOwn: false,
            timestampMs: 1000,
            body: body,
            kind: .text,
            roomId: "!room:example.com"
        )
        return SourceWizardParser.classifyBotMessage(
            network: network,
            message: msg,
            lastCommand: "logout",
            awaitingManagementRoom: false,
            awaitingCancel: false
        )
    }

    func testClassifiesEmptyLogoutLoginsAsLogoutSuccess() {
        XCTAssertEqual(classifyLogoutReply("Usage: `!wa logout <login ID>`\n\nYour logins:"), .logoutSuccess)
    }

    func testDoesNotClassifyLogoutLoginsWithoutBackticksAsLogoutSuccess() {
        XCTAssertNotEqual(classifyLogoutReply("Your logins:\n- alice (Alice) - CONNECTED"), .logoutSuccess)
    }

    func testShowsUnparsedLogoutLoginsAsPlainPromptInsteadOfWebLogin() {
        let body = "Your logins:\n- alice (Alice) - CONNECTED"
        XCTAssertEqual(
            classifyLogoutReply(body, network: .linkedin),
            .prompt(.genericInput(instruction: body, fieldLabel: "Risposta"))
        )
    }

    func testDetectsListedLoginsWithoutBackticks() {
        XCTAssertTrue(SourceWizardParser.hasNoListedLogins(in: "Usage: `!wa logout <login ID>`\n\nYour logins:"))
        XCTAssertFalse(SourceWizardParser.hasNoListedLogins(in: "Your logins:\n- alice (Alice) - CONNECTED"))
        XCTAssertFalse(SourceWizardParser.hasNoListedLogins(in: "Your logins:\n1. alice (Alice)"))
        XCTAssertFalse(SourceWizardParser.hasNoListedLogins(in: "Your logins:\n2) alice (Alice)"))
        XCTAssertFalse(SourceWizardParser.hasNoListedLogins(in: "Your logins:\n• alice (Alice)"))
        XCTAssertFalse(SourceWizardParser.hasNoListedLogins(in: "Your logins:\n+ alice (Alice)"))
    }
}
