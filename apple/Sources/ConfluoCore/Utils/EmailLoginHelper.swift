import Foundation

public enum EmailLoginHelper {
    public static let smtpPorts: [Int] = [465, 587]

    public static func isPlausibleEmailAddress(_ address: String) -> Bool {
        let trimmed = address.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !trimmed.contains(where: \.isWhitespace) else {
            return false
        }
        let parts = trimmed.split(separator: "@", omittingEmptySubsequences: false)
        guard parts.count == 2 else { return false }
        let local = parts[0]
        let domain = parts[1]
        return !local.isEmpty && domain.contains(".") && !domain.hasPrefix(".") && !domain.hasSuffix(".")
    }

    public static func isInputValid(email: String, password: String) -> Bool {
        isPlausibleEmailAddress(email) && !password.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    public static func buildLoginCommand(
        email: String,
        password: String,
        imapHost: String? = nil,
        smtpHost: String? = nil,
        smtpPort: Int? = nil
    ) -> String {
        var payload: [String: Any] = [
            "email": email.trimmingCharacters(in: .whitespacesAndNewlines),
            "password": password,
        ]
        if let imap = imapHost?.trimmingCharacters(in: .whitespacesAndNewlines), !imap.isEmpty {
            payload["imap_host"] = imap
        }
        if let smtp = smtpHost?.trimmingCharacters(in: .whitespacesAndNewlines), !smtp.isEmpty {
            payload["smtp_host"] = smtp
        }
        if let port = smtpPort {
            payload["smtp_port"] = port
        }
        guard let data = try? JSONSerialization.data(withJSONObject: payload, options: [.sortedKeys]),
              let json = String(data: data, encoding: .utf8) else {
            return "login {}"
        }
        return "login \(json)"
    }

    public static func errorMessage(from botMessage: String?) -> String? {
        guard let msg = botMessage else { return nil }
        let trimmed = msg.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let prefix = "login email fallito"
        guard trimmed.hasPrefix(prefix) else { return nil }
        let remainder = trimmed.dropFirst(prefix.count)
        if let first = remainder.first, first.isLetter || first.isNumber {
            return nil
        }
        return msg
    }
}
