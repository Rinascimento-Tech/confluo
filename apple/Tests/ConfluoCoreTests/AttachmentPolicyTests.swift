import XCTest
@testable import ConfluoCore

final class AttachmentPolicyTests: XCTestCase {
    func testSanitizeBlocksPathTraversalAndInvalidChars() {
        let result = AttachmentPolicy.sanitizeFilename("../../etc/passwd?bad*.pdf", mimeType: "application/pdf")
        XCTAssertFalse(result.contains("/"))
        XCTAssertFalse(result.contains("\\"))
        XCTAssertFalse(result.contains(".."))
        XCTAssertFalse(result.contains("?"))
        XCTAssertFalse(result.contains("*"))
        XCTAssertTrue(result.hasSuffix(".pdf"))
    }

    func testSanitizeHandlesBackslashesBlankAndMimeExtension() {
        XCTAssertEqual(AttachmentPolicy.sanitizeFilename("..\\secret\\doc.pdf", mimeType: nil), "doc.pdf")
        XCTAssertEqual(AttachmentPolicy.sanitizeFilename("   ", mimeType: "image/png"), "allegato.png")
        XCTAssertEqual(AttachmentPolicy.sanitizeFilename("fattura", mimeType: "application/pdf"), "fattura.pdf")
    }

    func testSanitizeTruncatesLongNamesPreservingExtension() {
        let longName = String(repeating: "a", count: 220) + ".mp4"
        let result = AttachmentPolicy.sanitizeFilename(longName, mimeType: "video/mp4")
        XCTAssertLessThanOrEqual(result.count, 120)
        XCTAssertTrue(result.hasSuffix(".mp4"))
    }

    func testUniqueTargetURLDeduplicatesExistingFiles() throws {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("confluo-attachment-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }

        let first = AttachmentPolicy.uniqueTargetURL(in: dir, filename: "report.pdf")
        XCTAssertEqual(first.lastPathComponent, "report.pdf")
        try Data("ok".utf8).write(to: first)

        let second = AttachmentPolicy.uniqueTargetURL(in: dir, filename: "report.pdf")
        XCTAssertEqual(second.lastPathComponent, "report (1).pdf")
    }
}
