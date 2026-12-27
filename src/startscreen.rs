//! Start (empty) screen layout helpers (ADR-117): pure logic
//! for column sizing, hero visibility, recent folder display,
//! age labels and filter matching — unit-testable headlessly.

use std::path::Path;

/// Central column: at most 760pt, at least 24pt gutters.
pub fn column_width(viewport_w: f32) -> f32 {
    (viewport_w - 48.0).clamp(0.0, 760.0)
}

/// Hero/logo shows only when the window is tall enough that
/// drop zone + recents stay above the fold.
pub fn hero_visible(viewport_h: f32) -> bool {
    viewport_h >= 800.0
}

/// Folder shown under a recent: relative to home / share root,
/// never gvfs or IP noise. Full path lives in the tooltip.
pub fn relative_folder(path: &Path, home: &Path) -> String {
    let parent = path.parent().unwrap_or(path);
    let text = parent.to_string_lossy();
    // gvfs SMB: .../gvfs/smb-share:server=IP,share=NAME/rest
    if let Some(idx) = text.find("smb-share:") {
        let rest = &text[idx..];
        if let Some(share_at) = rest.find("share=") {
            let after = &rest[share_at + 6..];
            return after.to_string();
        }
    }
    if let Ok(rel) = parent.strip_prefix(home) {
        if rel.as_os_str().is_empty() {
            return "~".to_string();
        }
        return format!("~/{}", rel.display());
    }
    parent.display().to_string()
}

/// Human age from seconds.
pub fn age_label(secs: u64) -> String {
    if secs < 3600 {
        format!("{}m ago", (secs / 60).max(1))
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86_400)
    }
}

pub fn matches_filter(name: &str, folder: &str, filter: &str) -> bool {
    let f = filter.trim().to_lowercase();
    f.is_empty() || name.to_lowercase().contains(&f) || folder.to_lowercase().contains(&f)
}

/// True for gvfs SMB mounts (offline/reconnect affordance).
pub fn is_smb_path(path: &Path) -> bool {
    path.to_string_lossy().contains("smb-share")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn column_max_760_min_24_gutters() {
        assert_eq!(column_width(1920.0), 760.0);
        assert_eq!(column_width(1220.0), 760.0);
        assert_eq!(column_width(700.0), 652.0);
        assert!(column_width(500.0) <= 452.0);
    }

    #[test]
    fn hero_hidden_below_800_height() {
        assert!(hero_visible(1080.0));
        assert!(hero_visible(800.0));
        assert!(!hero_visible(683.0));
    }

    #[test]
    fn folder_relative_no_gvfs_ip_noise() {
        let home = PathBuf::from("/home/urbish");
        assert_eq!(
            relative_folder(&home.join("Documents/Study/notes.pdf"), &home),
            "~/Documents/Study"
        );
        let smb = PathBuf::from(
            "/run/user/1000/gvfs/smb-share:server=100.72.119.54,share=documents/Study/6th-sem/E-Com/notes.pdf",
        );
        let rel = relative_folder(&smb, &home);
        assert_eq!(rel, "documents/Study/6th-sem/E-Com");
        assert!(!rel.contains("gvfs") && !rel.contains("100.72"));
        assert!(is_smb_path(&smb));
    }

    #[test]
    fn age_and_filter() {
        assert_eq!(age_label(120), "2m ago");
        assert_eq!(age_label(7200), "2h ago");
        assert_eq!(age_label(172_800), "2d ago");
        assert!(matches_filter("E-Com Notes.pdf", "~/Documents", "e-com"));
        assert!(!matches_filter(
            "E-Com Notes.pdf",
            "~/Documents",
            "compiler"
        ));
        assert!(matches_filter("x.pdf", "y", ""));
    }
}
