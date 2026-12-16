//! Where a download's bytes land, and under what name.
//!
//! The pane's program names the files — `sz foo.tar`, `tsz -r src/` — and
//! a name from the far end is untrusted twice over: it may carry path
//! separators that would climb out of the download directory, and it may
//! spell characters the local filesystem refuses. Both are settled here,
//! before anything is opened, so a transfer session never opens a path the
//! sender chose.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The sender's name, reduced to something safe to open here.
///
/// Path components (both separators, on every platform) are dropped —
/// `../../etc/passwd` becomes `passwd`, `src/main.rs` becomes `main.rs` —
/// and the residue of a Windows-forbidden character (`< > : " | ? *`) is
/// spelled as `_`, since a Unix-named file can easily hold one. A name that
/// empties out entirely still needs somewhere to go: `unnamed`.
pub(crate) fn sanitize_remote_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let base = trimmed
        .rsplit(['/', '\\'])
        .find(|part| !part.is_empty() && *part != "." && *part != "..")
        .unwrap_or("");
    let mut cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            c if (c as u32) < 0x20 => '_',
            c => c,
        })
        .collect();
    // Trailing dots and spaces are silently eaten by Windows; a name that
    // would lose its extension to that is better off spelled another way.
    while cleaned.ends_with('.') || cleaned.ends_with(' ') {
        cleaned.pop();
    }
    if cleaned.is_empty() {
        cleaned.push_str("unnamed");
    }
    cleaned
}

/// The first free `dir/name (n)`, claiming the answer so a second file in
/// the same session cannot land on it. Backed by the SFTP panel's numbering
/// rule, so downloads from both features share one naming habit.
pub(crate) fn save_path(dir: &Path, name: &str, claimed: &mut HashSet<PathBuf>) -> Option<PathBuf> {
    let path = crate::ui::sftp::free_local_path(dir, name, claimed)?;
    claimed.insert(path.clone());
    Some(path)
}

/// Human-readable size, one decimal past the unit — the SFTP panel's own
/// spelling, so the transfer bar and the Files panel agree.
pub(crate) fn human_size(bytes: u64) -> String {
    crate::ui::sftp::human_size(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_path_is_cut_to_a_local_name() {
        assert_eq!(sanitize_remote_name("report.pdf"), "report.pdf");
        assert_eq!(sanitize_remote_name("/var/log/audit.log"), "audit.log");
        assert_eq!(sanitize_remote_name("src/main.rs"), "main.rs");
        assert_eq!(sanitize_remote_name("C:\\data\\db.sqlite"), "db.sqlite");
    }

    #[test]
    fn a_traversal_climbs_nowhere() {
        assert_eq!(sanitize_remote_name("../../etc/passwd"), "passwd");
        assert_eq!(
            sanitize_remote_name("..\\..\\Windows\\system32"),
            "system32"
        );
        assert_eq!(sanitize_remote_name("/.."), "unnamed");
        assert_eq!(sanitize_remote_name("..."), "unnamed");
    }

    #[test]
    fn characters_this_filesystem_refuses_are_spelled_out() {
        assert_eq!(sanitize_remote_name("what?when"), "what_when");
        assert_eq!(sanitize_remote_name("a<b>c:d"), "a_b_c_d");
        assert_eq!(sanitize_remote_name("weird\x07name"), "weird_name");
    }

    #[test]
    fn windows_eaten_endings_are_trimmed() {
        assert_eq!(sanitize_remote_name("readme. "), "readme");
        assert_eq!(sanitize_remote_name("dots..."), "dots");
    }

    #[test]
    fn a_second_choice_never_lands_on_the_first() {
        let dir = std::env::temp_dir();
        let name = format!("tty7-transfer-test-{}", std::process::id());
        let mut claimed = HashSet::new();
        let first = save_path(&dir, &name, &mut claimed).unwrap();
        assert!(first.ends_with(&name));
        let second = save_path(&dir, &name, &mut claimed).unwrap();
        assert_ne!(first, second, "the claimed set must reserve the name");
        let _ = std::fs::remove_file(first);
        let _ = std::fs::remove_file(second);
    }
}
