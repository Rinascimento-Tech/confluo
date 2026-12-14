import Foundation

public struct MentionCandidate: Hashable, Sendable, Identifiable {
    public var id: String { userId }
    public let userId: String
    public let displayName: String

    public init(userId: String, displayName: String) {
        self.userId = userId
        self.displayName = displayName
    }

    public var handle: String {
        let stripped = userId.hasPrefix("@") ? String(userId.dropFirst()) : userId
        return stripped.split(separator: ":").first.map(String.init) ?? stripped
    }
}

public struct ActiveMentionQuery: Equatable, Sendable {
    public let range: Range<String.Index>
    public let query: String

    public init(range: Range<String.Index>, query: String) {
        self.range = range
        self.query = query
    }
}

public struct OutgoingMentionPayload: Equatable, Sendable {
    public let plainBody: String
    public let formattedHtml: String?
    public let mentionedUserIds: [String]
}

public enum MentionPolicy {
    private static let maxQueryLength = 40
    private static let boundaryChars: Set<Character> = ["(", "[", ",", ";", ":", "{"]

    public static func extractActiveQuery(in text: String) -> ActiveMentionQuery? {
        guard !text.isEmpty else { return nil }
        var idx = text.endIndex
        while idx > text.startIndex {
            idx = text.index(before: idx)
            let ch = text[idx]
            if ch == "@" {
                let precededByBoundary: Bool
                if idx == text.startIndex {
                    precededByBoundary = true
                } else {
                    let prev = text[text.index(before: idx)]
                    precededByBoundary = prev.isWhitespace || boundaryChars.contains(prev)
                }
                guard precededByBoundary else { return nil }
                let queryStart = text.index(after: idx)
                let query = String(text[queryStart..<text.endIndex])
                if query.count > maxQueryLength || query.contains("\n") {
                    return nil
                }
                return ActiveMentionQuery(range: idx..<text.endIndex, query: query)
            }
            if ch.isWhitespace {
                return nil
            }
        }
        return nil
    }

    public static func filterCandidates(
        _ candidates: [MentionCandidate],
        query: String,
        selfUserId: String? = nil,
        maxResults: Int = 6
    ) -> [MentionCandidate] {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        var seen: Set<String> = []
        let filtered = candidates.filter { c in
            guard !c.userId.isEmpty,
                  c.userId != selfUserId,
                  !isControlBotUserId(c.userId),
                  seen.insert(c.userId).inserted else {
                return false
            }
            if q.isEmpty { return true }
            return c.displayName.lowercased().contains(q)
                || c.handle.lowercased().contains(q)
                || c.userId.lowercased().contains(q)
        }
        let sorted = filtered.sorted { lhs, rhs in
            let lPrefix = !q.isEmpty && lhs.displayName.lowercased().hasPrefix(q)
            let rPrefix = !q.isEmpty && rhs.displayName.lowercased().hasPrefix(q)
            if lPrefix != rPrefix { return lPrefix }
            return lhs.displayName.lowercased() < rhs.displayName.lowercased()
        }
        return Array(sorted.prefix(maxResults))
    }

    public static func applySelection(
        in text: String,
        activeQuery: ActiveMentionQuery,
        candidate: MentionCandidate
    ) -> String {
        var result = text
        result.replaceSubrange(activeQuery.range, with: "@\(candidate.displayName) ")
        return result
    }

    public static func buildOutgoingPayload(
        body: String,
        selectedMentions: [MentionCandidate]
    ) -> OutgoingMentionPayload {
        guard !selectedMentions.isEmpty, !body.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            return OutgoingMentionPayload(plainBody: body, formattedHtml: nil, mentionedUserIds: [])
        }
        var seen: Set<String> = []
        let active: [(MentionCandidate, String)] = selectedMentions
            .filter {
                !$0.userId.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                    && !isControlBotUserId($0.userId)
                    && !$0.displayName.isEmpty
                    && seen.insert($0.userId).inserted
            }
            .map { ($0, "@\($0.displayName)") }
            .filter { body.contains($0.1) }
            .sorted { $0.1.count > $1.1.count }

        guard !active.isEmpty else {
            return OutgoingMentionPayload(plainBody: body, formattedHtml: nil, mentionedUserIds: [])
        }

        var html = ""
        var matchedIds: [String] = []
        var matchedSet: Set<String> = []
        var idx = body.startIndex

        while idx < body.endIndex {
            let slice = body[idx...]
            let matched = active.first { _, token in
                guard slice.hasPrefix(token) else { return false }
                let prevOk: Bool
                if idx == body.startIndex {
                    prevOk = true
                } else {
                    let prev = body[body.index(before: idx)]
                    prevOk = prev.isWhitespace || boundaryChars.contains(prev)
                }
                let afterIdx = body.index(idx, offsetBy: token.count)
                let nextOk = afterIdx == body.endIndex || !(body[afterIdx].isLetter || body[afterIdx].isNumber)
                return prevOk && nextOk
            }

            if let (candidate, token) = matched {
                if matchedSet.insert(candidate.userId).inserted {
                    matchedIds.append(candidate.userId)
                }
                let encoded = percentEncodeMatrixId(candidate.userId)
                html += "<a href=\"https://matrix.to/#/\(encoded)\">\(escapeHtml(candidate.displayName))</a>"
                idx = body.index(idx, offsetBy: token.count)
            } else {
                html += escapeChar(body[idx])
                idx = body.index(after: idx)
            }
        }

        guard !matchedIds.isEmpty else {
            return OutgoingMentionPayload(plainBody: body, formattedHtml: nil, mentionedUserIds: [])
        }

        return OutgoingMentionPayload(
            plainBody: body,
            formattedHtml: html,
            mentionedUserIds: matchedIds
        )
    }

    private static func isControlBotUserId(_ userId: String) -> Bool {
        let trimmed = userId.hasPrefix("@") ? String(userId.dropFirst()) : userId
        let localpart = trimmed.split(separator: ":").first.map { String($0).lowercased() } ?? ""
        return localpart == "confluo_ai" || localpart == "confluo-ai"
            || localpart == "heisenbridge" || localpart.hasSuffix("bot")
    }

    private static func percentEncodeMatrixId(_ userId: String) -> String {
        let allowed = CharacterSet(
            charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~"
        )
        return userId.addingPercentEncoding(withAllowedCharacters: allowed) ?? escapeHtml(userId)
    }

    private static func escapeHtml(_ raw: String) -> String {
        raw.map { escapeChar($0) }.joined()
    }

    private static func escapeChar(_ ch: Character) -> String {
        switch ch {
        case "&": return "&amp;"
        case "<": return "&lt;"
        case ">": return "&gt;"
        case "\"": return "&quot;"
        case "'": return "&#39;"
        case "\n", "\r\n": return "<br/>"
        default: return String(ch)
        }
    }
}
