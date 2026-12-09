//! Embedded original JourneyMap WebMap frontend assets with `JOURNEYMAP_WEBMAP_ASSETS_ROOT` override.

use include_dir::{Dir, include_dir};
use std::path::PathBuf;

static EMBEDDED_WEB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/assets/web");

#[derive(Debug, Clone)]
pub struct AssetLoader {
    override_root: Option<PathBuf>,
}

impl Default for AssetLoader {
    fn default() -> Self {
        Self::new(std::env::var_os("JOURNEYMAP_WEBMAP_ASSETS_ROOT").map(PathBuf::from))
    }
}

impl AssetLoader {
    #[must_use]
    pub fn new(override_root: Option<PathBuf>) -> Self {
        Self { override_root }
    }

    #[must_use]
    pub fn read_asset(&self, url_path: &str) -> Option<(Vec<u8>, &'static str)> {
        let trimmed = url_path.trim_start_matches('/');
        let rel = if trimmed.is_empty() { "index.html" } else { trimmed };
        // Reject path traversal cleanly.
        if rel.split('/').any(|seg| seg == ".." || seg == "." || seg.contains('\\')) {
            return None;
        }

        let mime = content_type_for_path(rel);

        if let Some(root) = &self.override_root {
            let candidate = root.join(rel);
            if candidate.is_file()
                && let Ok(bytes) = std::fs::read(&candidate)
            {
                return Some((bytes, mime));
            }
        }

        EMBEDDED_WEB
            .get_file(rel)
            .map(|f| (f.contents().to_vec(), mime))
    }
}

#[must_use]
pub fn content_type_for_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".html") || lower.ends_with(".htm") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".ico") {
        "image/x-icon"
    } else if lower.ends_with(".json") || lower.ends_with(".map") {
        "application/json; charset=utf-8"
    } else if lower.ends_with(".txt") || lower.ends_with(".log") {
        "text/plain; charset=utf-8"
    } else {
        "application/octet-stream"
    }
}
