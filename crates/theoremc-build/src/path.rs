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

    #[rstest::rstest]
    #[case("theorems/with space", "λ.theorem", "theorems/with space/λ.theorem")]
    #[case("", "case.theorem", "case.theorem")]
    fn relative_join(#[case] parent: &str, #[case] name: &str, #[case] expected: &str) {
        assert_eq!(
            join(Utf8Path::new(parent), name).as_str(),
            expected,
            "relative joins preserve UTF-8 and slash separators"
        );
    }
}
