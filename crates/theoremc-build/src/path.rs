//! Platform-independent relative theorem path construction.

use camino::{Utf8Path, Utf8PathBuf};

/// Joins one UTF-8 entry name to a crate-relative path using `/` separators.
///
/// Literal forward slashes keep serialized paths independent of host rules.
pub(crate) fn join(parent: &Utf8Path, name: &str) -> Utf8PathBuf {
    if parent.as_str().is_empty() {
        Utf8PathBuf::from(name)
    } else {
        Utf8PathBuf::from(format!("{}/{}", parent.as_str(), name))
    }
}

#[cfg(test)]
mod tests {
    //! Tests for stable crate-relative path joining.

    use camino::Utf8Path;

    use super::join;

    #[test]
    fn joined_paths_keep_forward_slashes_and_unicode_segments() {
        assert_eq!(
            join(Utf8Path::new("theorems"), "with space/λ.theorem"),
            Utf8Path::new("theorems/with space/λ.theorem").to_path_buf(),
            "relative joins preserve UTF-8 and slash separators"
        );
    }

    #[test]
    fn empty_parent_joins_to_the_entry() {
        assert_eq!(
            join(Utf8Path::new(""), "case.theorem"),
            Utf8Path::new("case.theorem").to_path_buf(),
            "root entries remain crate relative"
        );
    }
}
