use std::path::{Path, PathBuf};

const MAX_FILENAME_LEN: usize = 120;

/// Resolves a safe lowercase file extension from a filename or MIME type.
pub fn extension_for_media(filename: Option<&str>, mime_type: Option<&str>) -> String {
    if let Some(name) = filename {
        let leaf = name.rsplit(['/', '\\']).next().unwrap_or(name);
        if let Some((_, ext)) = leaf.rsplit_once('.') {
            let clean = ext.trim().to_ascii_lowercase();
            if !clean.is_empty()
                && clean.len() <= 10
                && clean.chars().all(|c| c.is_ascii_alphanumeric())
            {
                return clean;
            }
        }
    }

    let normalized = mime_type
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    match normalized.as_str() {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/heic" => "heic",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "video/webm" => "webm",
        "video/x-matroska" => "mkv",
        "audio/mpeg" => "mp3",
        "audio/ogg" | "audio/opus" => "ogg",
        "audio/wav" | "audio/x-wav" => "wav",
        "audio/mp4" | "audio/aac" | "audio/m4a" => "m4a",
        "application/pdf" => "pdf",
        "application/zip" | "application/x-zip-compressed" => "zip",
        "text/plain" => "txt",
        "text/csv" => "csv",
        "application/json" => "json",
        _ => "bin",
    }
    .to_string()
}

/// Sanitizes an untrusted attachment filename against path traversal and invalid filesystem chars.
pub fn sanitize_attachment_filename(raw_name: Option<&str>, mime_type: Option<&str>) -> String {
    let leaf = raw_name
        .unwrap_or("")
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();

    let mut cleaned = String::with_capacity(leaf.len());
    for ch in leaf.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", ".");
    }
    let cleaned = cleaned.trim_matches(|c: char| c == '.' || c == ' ' || c == '_');

    let ext = extension_for_media((!cleaned.is_empty()).then_some(cleaned), mime_type);
    let stem = if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "allegato".to_string()
    } else if let Some((base, existing_ext)) = cleaned.rsplit_once('.') {
        if !base.is_empty() && existing_ext.eq_ignore_ascii_case(&ext) {
            base.to_string()
        } else {
            cleaned.to_string()
        }
    } else {
        cleaned.to_string()
    };

    let max_stem = MAX_FILENAME_LEN.saturating_sub(ext.len() + 1).max(16);
    let truncated: String = stem.chars().take(max_stem).collect();
    let final_stem = truncated.trim_matches(|c: char| c == '.' || c == ' ' || c == '_');
    let final_stem = if final_stem.is_empty() {
        "allegato"
    } else {
        final_stem
    };

    format!("{final_stem}.{ext}")
}

/// Returns a non-colliding path in `dir` for `filename` (e.g. `report (1).pdf`).
pub fn unique_download_path(dir: &Path, filename: &str) -> PathBuf {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = match filename.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (filename, String::new()),
    };
    let mut counter = 1u32;
    loop {
        let next = dir.join(format!("{stem} ({counter}){ext}"));
        if !next.exists() {
            return next;
        }
        counter += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_blocks_path_traversal_and_invalid_chars() {
        let name = sanitize_attachment_filename(Some("../../etc/passwd?bad*.pdf"), Some("application/pdf"));
        assert!(!name.contains('/'));
        assert!(!name.contains('\\'));
        assert!(!name.contains(".."));
        assert!(!name.contains('?'));
        assert!(!name.contains('*'));
        assert!(name.ends_with(".pdf"));
    }

    #[test]
    fn sanitize_handles_windows_paths_and_blank_names() {
        assert_eq!(
            sanitize_attachment_filename(Some("..\\secret\\doc.pdf"), None),
            "doc.pdf"
        );
        assert_eq!(
            sanitize_attachment_filename(Some("   "), Some("image/png")),
            "allegato.png"
        );
        assert_eq!(
            sanitize_attachment_filename(Some("fattura"), Some("application/pdf")),
            "fattura.pdf"
        );
    }

    #[test]
    fn sanitize_truncates_long_names_preserving_extension() {
        let long_name = format!("{}.mp4", "x".repeat(220));
        let sanitized = sanitize_attachment_filename(Some(&long_name), Some("video/mp4"));
        assert!(sanitized.len() <= MAX_FILENAME_LEN);
        assert!(sanitized.ends_with(".mp4"));
    }

    #[test]
    fn unique_download_path_deduplicates_existing_files() {
        let dir = std::env::temp_dir().join(format!("confluo_dl_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let first = unique_download_path(&dir, "report.pdf");
        assert_eq!(first.file_name().unwrap(), "report.pdf");
        std::fs::write(&first, b"a").unwrap();

        let second = unique_download_path(&dir, "report.pdf");
        assert_eq!(second.file_name().unwrap(), "report (1).pdf");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
