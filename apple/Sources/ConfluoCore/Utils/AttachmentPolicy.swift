import Foundation

public enum AttachmentPolicy {
    private static let maxFilenameLength = 120
    private static let invalidCharacters = CharacterSet(charactersIn: "<>:\"/\\|?*")
        .union(.controlCharacters)

    private static let mimeToExtension: [String: String] = [
        "image/png": "png",
        "image/jpeg": "jpg",
        "image/jpg": "jpg",
        "image/webp": "webp",
        "image/gif": "gif",
        "image/heic": "heic",
        "video/mp4": "mp4",
        "video/quicktime": "mov",
        "video/webm": "webm",
        "video/x-matroska": "mkv",
        "audio/mpeg": "mp3",
        "audio/ogg": "ogg",
        "audio/opus": "ogg",
        "audio/wav": "wav",
        "audio/x-wav": "wav",
        "audio/mp4": "m4a",
        "audio/aac": "m4a",
        "audio/m4a": "m4a",
        "application/pdf": "pdf",
        "application/zip": "zip",
        "application/x-zip-compressed": "zip",
        "text/plain": "txt",
        "text/csv": "csv",
        "application/json": "json",
    ]

    public static func mediaFileExtension(filename: String?, mimeType: String?) -> String {
        if let filename {
            let normalized = filename.replacingOccurrences(of: "\\", with: "/")
            let leaf = normalized.split(separator: "/").last.map(String.init) ?? normalized
            let ext = (leaf as NSString).pathExtension.lowercased()
            if !ext.isEmpty && ext.count <= 10 && ext.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber) }) {
                return ext
            }
        }
        let normalizedMime = (mimeType ?? "")
            .split(separator: ";")
            .first
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() } ?? ""
        return mimeToExtension[normalizedMime] ?? "bin"
    }

    public static func sanitizeFilename(
        _ rawName: String?,
        mimeType: String?,
        fallbackPrefix: String = "allegato"
    ) -> String {
        let normalized = (rawName ?? "").replacingOccurrences(of: "\\", with: "/")
        let leaf = normalized.split(separator: "/").last.map(String.init) ?? ""

        var cleanedScalars: [UnicodeScalar] = []
        cleanedScalars.reserveCapacity(leaf.unicodeScalars.count)
        for scalar in leaf.unicodeScalars {
            if invalidCharacters.contains(scalar) {
                cleanedScalars.append("_")
            } else {
                cleanedScalars.append(scalar)
            }
        }
        var cleaned = String(String.UnicodeScalarView(cleanedScalars))
        while cleaned.contains("..") {
            cleaned = cleaned.replacingOccurrences(of: "..", with: ".")
        }
        let trimSet = CharacterSet(charactersIn: ". _")
        cleaned = cleaned.trimmingCharacters(in: trimSet)

        let ext = mediaFileExtension(filename: cleaned.isEmpty ? nil : cleaned, mimeType: mimeType)
        let stem: String
        if cleaned.isEmpty || cleaned == "." || cleaned == ".." {
            stem = fallbackPrefix
        } else if let dotIndex = cleaned.lastIndex(of: ".") {
            let existingExt = String(cleaned[cleaned.index(after: dotIndex)...]).lowercased()
            let base = String(cleaned[..<dotIndex])
            if !base.isEmpty && existingExt == ext {
                stem = base
            } else {
                stem = cleaned
            }
        } else {
            stem = cleaned
        }

        let maxStem = max(16, maxFilenameLength - ext.count - 1)
        let truncated = String(stem.prefix(maxStem)).trimmingCharacters(in: trimSet)
        let finalStem = truncated.isEmpty ? fallbackPrefix : truncated
        return "\(finalStem).\(ext)"
    }

    public static func uniqueTargetURL(
        in directory: URL,
        filename: String,
        fileManager: FileManager = .default
    ) -> URL {
        var candidate = directory.appendingPathComponent(filename)
        if !fileManager.fileExists(atPath: candidate.path) {
            return candidate
        }
        let nsName = filename as NSString
        let ext = nsName.pathExtension
        let stem = ext.isEmpty ? filename : nsName.deletingPathExtension
        var counter = 1
        while fileManager.fileExists(atPath: candidate.path) {
            let nextName = ext.isEmpty ? "\(stem) (\(counter))" : "\(stem) (\(counter)).\(ext)"
            candidate = directory.appendingPathComponent(nextName)
            counter += 1
        }
        return candidate
    }
}
