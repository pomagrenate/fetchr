use std::path::{Path, PathBuf};
use url::Url;

/// Resolves a safe filename from a URL path or standard `Content-Disposition` string.
pub fn extract_filename(url_str: &str, content_disposition: Option<&str>) -> String {
    // 1. Try Content-Disposition header first
    if let Some(cd) = content_disposition {
        if let Some(name) = parse_content_disposition(cd) {
            let sanitized = sanitize_filename::sanitize(&name);
            if !sanitized.is_empty() {
                return sanitized;
            }
        }
    }

    // 2. Try URL path segment
    if let Ok(url) = Url::parse(url_str) {
        if let Some(mut segments) = url.path_segments() {
            if let Some(last) = segments.next_back() {
                let decoded = percent_encoding::percent_decode_str(last)
                    .decode_utf8_lossy()
                    .to_string();
                let sanitized = sanitize_filename::sanitize(&decoded);
                if !sanitized.is_empty() && sanitized != "/" {
                    return sanitized;
                }
            }
        }
    }

    // 3. Fallback default
    "download.bin".to_string()
}

/// Parses the filename from Content-Disposition header string.
fn parse_content_disposition(cd: &str) -> Option<String> {
    // Handles filename*=utf-8''filename.ext
    if let Some(idx) = cd.to_lowercase().find("filename*=") {
        let rest = &cd[idx + 10..];
        let val = rest.split(';').next()?.trim();
        let val = val.trim_matches('"');
        if let Some(encoded_idx) = val.to_lowercase().find("utf-8''") {
            let encoded = &val[encoded_idx + 7..];
            if let Ok(decoded) = percent_encoding::percent_decode_str(encoded).decode_utf8() {
                return Some(decoded.to_string());
            }
        }
    }

    // Handles filename="filename.ext" or filename=filename.ext
    if let Some(idx) = cd.to_lowercase().find("filename=") {
        let rest = &cd[idx + 9..];
        let val = rest.split(';').next()?.trim();
        let val = val.trim_matches('"');
        if !val.is_empty() {
            return Some(val.to_string());
        }
    }

    None
}

/// Resolves a unique file path if target file already exists and overwrite is false.
pub fn resolve_unique_path(target_path: &Path) -> PathBuf {
    if !target_path.exists() {
        return target_path.to_path_buf();
    }

    let parent = target_path.parent().unwrap_or_else(|| Path::new(""));
    let stem = target_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = target_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e))
        .unwrap_or_default();

    let mut counter = 1;
    loop {
        let new_name = format!("{} ({}){}", stem, counter, ext);
        let candidate = parent.join(new_name);
        if !candidate.exists() {
            return candidate;
        }
        counter += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_filename_url() {
        let name = extract_filename("https://example.com/files/ubuntu-24.04-desktop-amd64.iso?token=123", None);
        assert_eq!(name, "ubuntu-24.04-desktop-amd64.iso");
    }

    #[test]
    fn test_extract_filename_content_disposition() {
        let cd = "attachment; filename=\"custom_archive.zip\"";
        let name = extract_filename("https://example.com/download", Some(cd));
        assert_eq!(name, "custom_archive.zip");
    }

    #[test]
    fn test_extract_filename_content_disposition_utf8() {
        let cd = "attachment; filename*=UTF-8''hello%20world.txt";
        let name = extract_filename("https://example.com/download", Some(cd));
        assert_eq!(name, "hello world.txt");
    }
}
