using System.Text;
using Confluo.Core.Models;

namespace Confluo.Core.Attachments;

public static class AttachmentPolicy
{
    private const int MaxFilenameLength = 120;
    private static readonly HashSet<string> WindowsReservedNames = new(StringComparer.OrdinalIgnoreCase)
    {
        "CON", "PRN", "AUX", "NUL",
        "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
        "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    };

    public static string ResolveMediaExtension(string? fileName, string? mimeType, MessageKind kind)
    {
        if (!string.IsNullOrWhiteSpace(fileName))
        {
            var leaf = fileName.Replace('\\', '/').Split('/').LastOrDefault() ?? fileName;
            var ext = Path.GetExtension(leaf).TrimStart('.');
            if (ext.Length is > 0 and <= 10 && ext.All(char.IsLetterOrDigit))
            {
                return ext.ToLowerInvariant();
            }
        }

        var normalizedMime = mimeType?.Split(';')[0].Trim().ToLowerInvariant();
        return normalizedMime switch
        {
            "image/jpeg" or "image/jpg" => "jpg",
            "image/png" => "png",
            "image/gif" => "gif",
            "image/webp" => "webp",
            "image/heic" => "heic",
            "video/mp4" => "mp4",
            "video/webm" => "webm",
            "video/quicktime" => "mov",
            "video/x-matroska" => "mkv",
            "audio/ogg" or "audio/opus" => "ogg",
            "audio/mpeg" => "mp3",
            "audio/mp4" or "audio/aac" or "audio/m4a" => "m4a",
            "audio/wav" or "audio/x-wav" => "wav",
            "application/pdf" => "pdf",
            "application/zip" or "application/x-zip-compressed" => "zip",
            "text/plain" => "txt",
            "text/csv" => "csv",
            "application/json" => "json",
            _ => kind switch
            {
                MessageKind.Image => "png",
                MessageKind.Video => "mp4",
                MessageKind.Audio => "ogg",
                _ => "bin",
            },
        };
    }

    public static string SanitizeFilename(
        string? rawName,
        string? mimeType,
        MessageKind kind = MessageKind.File,
        string fallbackPrefix = "allegato")
    {
        var leaf = (rawName ?? string.Empty)
            .Replace('\\', '/')
            .Split('/')
            .LastOrDefault()
            ?.Trim() ?? string.Empty;

        var sb = new StringBuilder(leaf.Length);
        foreach (var ch in leaf)
        {
            if (char.IsControl(ch) || ch is '<' or '>' or ':' or '"' or '/' or '\\' or '|' or '?' or '*')
            {
                sb.Append('_');
            }
            else
            {
                sb.Append(ch);
            }
        }

        var cleaned = sb.ToString();
        while (cleaned.Contains("..", StringComparison.Ordinal))
        {
            cleaned = cleaned.Replace("..", ".", StringComparison.Ordinal);
        }

        cleaned = cleaned.Trim('.', ' ', '_');
        var ext = ResolveMediaExtension(string.IsNullOrEmpty(cleaned) ? null : cleaned, mimeType, kind);

        string stem;
        if (string.IsNullOrEmpty(cleaned) || cleaned is "." or "..")
        {
            stem = fallbackPrefix;
        }
        else
        {
            var dotIndex = cleaned.LastIndexOf('.');
            if (dotIndex > 0 && dotIndex < cleaned.Length - 1)
            {
                var existingExt = cleaned[(dotIndex + 1)..].ToLowerInvariant();
                stem = existingExt == ext ? cleaned[..dotIndex] : cleaned;
            }
            else
            {
                stem = cleaned;
            }
        }

        var maxStem = Math.Max(16, MaxFilenameLength - ext.Length - 1);
        if (stem.Length > maxStem)
        {
            stem = stem[..maxStem];
        }

        stem = stem.Trim('.', ' ', '_');
        if (string.IsNullOrEmpty(stem))
        {
            stem = fallbackPrefix;
        }
        else if (WindowsReservedNames.Contains(stem))
        {
            stem = $"_{stem}";
        }

        return $"{stem}.{ext}";
    }

    public static string ResolveUniquePath(string directory, string filename)
    {
        var candidate = Path.Combine(directory, filename);
        if (!File.Exists(candidate))
        {
            return candidate;
        }

        var stem = Path.GetFileNameWithoutExtension(filename);
        var ext = Path.GetExtension(filename);
        var counter = 1;
        while (File.Exists(candidate))
        {
            candidate = Path.Combine(directory, $"{stem} ({counter}){ext}");
            counter++;
        }

        return candidate;
    }
}
