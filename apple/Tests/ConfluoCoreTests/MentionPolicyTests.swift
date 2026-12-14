import XCTest
@testable import ConfluoCore

final class MentionPolicyTests: XCTestCase {
    func testExtractActiveQueryIgnoresEmails() {
        let q = MentionPolicy.extractActiveQuery(in: "Ciao @ali")
        XCTAssertEqual(q?.query, "ali")
        XCTAssertNil(MentionPolicy.extractActiveQuery(in: "test@example.com"))
        XCTAssertNil(MentionPolicy.extractActiveQuery(in: "ciao @alice oggi"))
    }

    func testFilterCandidatesExcludesSelfAndBots() {
        let candidates = [
            MentionCandidate(userId: "@alice:ex", displayName: "Alice"),
            MentionCandidate(userId: "@whatsappbot:ex", displayName: "WhatsApp Bot"),
            MentionCandidate(userId: "@me:ex", displayName: "Me"),
        ]
        let filtered = MentionPolicy.filterCandidates(candidates, query: "a", selfUserId: "@me:ex")
        XCTAssertEqual(filtered.map(\.userId), ["@alice:ex"])
    }

    func testBuildOutgoingPayloadGeneratesHtmlAndMentions() {
        let alice = MentionCandidate(userId: "@alice:ex", displayName: "Alice Rossi")
        let payload = MentionPolicy.buildOutgoingPayload(
            body: "Ciao @Alice Rossi <ok>!",
            selectedMentions: [alice]
        )
        XCTAssertEqual(payload.mentionedUserIds, ["@alice:ex"])
        XCTAssertTrue(payload.formattedHtml?.contains("https://matrix.to/#/%40alice%3Aex") == true)
        XCTAssertTrue(payload.formattedHtml?.contains(">Alice Rossi</a>") == true)
        XCTAssertTrue(payload.formattedHtml?.contains("&lt;ok&gt;") == true)
    }
}
