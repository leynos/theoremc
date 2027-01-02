//! Shared theorem-tree cases for direct and Cargo boundary tests.
use cap_std::fs_utf8::Dir;
use std::io;

/// One deterministic theorem tree and its expected public results.
#[derive(Debug)]
pub struct BuildCase {
    /// Stable case name used in test diagnostics.
    pub name: &'static str,
    /// Files and directories to create, in deliberate creation order.
    entries: &'static [Entry],
    /// Number of theorem files expected after discovery.
    pub theorem_count: usize,
    /// Exact directive lines expected from the prepared suite.
    pub directives: &'static [&'static str],
}
/// A file or directory materialized below the supplied capability root.
#[derive(Debug)]
enum Entry {
    /// Directory path relative to the crate root.
    Directory(&'static str),
    /// Symbolic link path and crate-relative target.
    #[cfg(unix)]
    Symlink(&'static str, &'static str),
    /// File path and exact bytes relative to the crate root.
    File(&'static str, &'static [u8]),
}
/// A valid theorem document shared by executable corpus cases.
const THEOREM: &[u8] = b"Theorem: Smoke\nAbout: Smoke theorem\nWitness:\n  - cover: \"true\"\n    because: \"reachable\"\nProve:\n  - assert: \"true\"\n    because: \"trivial\"\nEvidence:\n  kani:\n    unwind: 1\n    expect: SUCCESS\n";
/// Cases shared by unit, integration, and future CLI tests.
pub const CORPUS: &[BuildCase] = &[
    BuildCase {
        name: "no_theorem_root",
        entries: &[],
        theorem_count: 0,
        directives: &[
            "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
            "cargo::rerun-if-changed=theorems",
        ],
    },
    BuildCase {
        name: "empty_theorem_root",
        entries: &[Entry::Directory("theorems")],
        theorem_count: 0,
        directives: &[
            "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
            "cargo::rerun-if-changed=theorems",
        ],
    },
    BuildCase {
        name: "single_theorem",
        entries: &[Entry::File("theorems/one.theorem", THEOREM)],
        theorem_count: 1,
        directives: &[
            "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
            "cargo::rustc-cfg=theoremc_has_theorems",
            "cargo::rerun-if-changed=theorems",
            "cargo::rerun-if-changed=theorems/one.theorem",
        ],
    },
    BuildCase {
        name: "nested_with_ignored_files",
        entries: &[
            Entry::File("theorems/nested/one.theorem", THEOREM),
            Entry::File("theorems/readme.txt", b"ignore"),
        ],
        theorem_count: 1,
        directives: &[
            "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
            "cargo::rustc-cfg=theoremc_has_theorems",
            "cargo::rerun-if-changed=theorems",
            "cargo::rerun-if-changed=theorems/nested",
            "cargo::rerun-if-changed=theorems/nested/one.theorem",
        ],
    },
    BuildCase {
        name: "unsorted_creation",
        entries: &[
            Entry::File("theorems/z.theorem", THEOREM),
            Entry::File("theorems/a.theorem", THEOREM),
        ],
        theorem_count: 2,
        directives: &[
            "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
            "cargo::rustc-cfg=theoremc_has_theorems",
            "cargo::rerun-if-changed=theorems",
            "cargo::rerun-if-changed=theorems/a.theorem",
            "cargo::rerun-if-changed=theorems/z.theorem",
        ],
    },
    BuildCase {
        name: "unusual_names",
        entries: &[
            Entry::File("theorems/space name.theorem", b"s"),
            #[cfg(windows)]
            Entry::File("theorems/quote”name.theorem", b"q"),
            #[cfg(not(windows))]
            Entry::File("theorems/quote\"name.theorem", b"q"),
            Entry::File("theorems/é.theorem", b"u"),
        ],
        theorem_count: 3,
        directives: &[
            "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
            "cargo::rustc-cfg=theoremc_has_theorems",
            "cargo::rerun-if-changed=theorems",
            #[cfg(windows)]
            "cargo::rerun-if-changed=theorems/quote”name.theorem",
            #[cfg(not(windows))]
            "cargo::rerun-if-changed=theorems/quote\"name.theorem",
            "cargo::rerun-if-changed=theorems/space name.theorem",
            "cargo::rerun-if-changed=theorems/é.theorem",
        ],
    },
    #[cfg(not(windows))]
    BuildCase {
        name: "unwatched_directory",
        entries: &[Entry::File("theorems/trailing /one.theorem", THEOREM)],
        theorem_count: 1,
        directives: &[
            "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
            "cargo::rustc-cfg=theoremc_has_theorems",
            "cargo::rerun-if-changed=theorems",
            "cargo::warning=build.unwatched_path: \"theorems/trailing \"",
            "cargo::rerun-if-changed=theorems/trailing /one.theorem",
        ],
    },
    BuildCase {
        name: "mixed_tree",
        entries: &[
            Entry::File("theorems/z.theorem", THEOREM),
            #[cfg(windows)]
            Entry::File("theorems/a nested/quote”é.theorem", THEOREM),
            #[cfg(not(windows))]
            Entry::File("theorems/a nested/quote\"é.theorem", THEOREM),
            Entry::File("theorems/bidi-\u{202e}.theorem", THEOREM),
            Entry::File("theorems/ignored.txt", b"x"),
        ],
        theorem_count: 3,
        directives: &[
            "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
            "cargo::rustc-cfg=theoremc_has_theorems",
            "cargo::rerun-if-changed=theorems",
            "cargo::rerun-if-changed=theorems/a nested",
            #[cfg(windows)]
            "cargo::rerun-if-changed=theorems/a nested/quote”é.theorem",
            #[cfg(not(windows))]
            "cargo::rerun-if-changed=theorems/a nested/quote\"é.theorem",
            "cargo::rerun-if-changed=theorems/bidi-\u{202e}.theorem",
            "cargo::rerun-if-changed=theorems/z.theorem",
        ],
    },
    #[cfg(unix)]
    BuildCase {
        name: "symlinked_theorem",
        entries: &[
            Entry::File("theorems/target.theorem", THEOREM),
            Entry::Symlink("theorems/link.theorem", "target.theorem"),
        ],
        theorem_count: 0,
        directives: &[],
    },
    BuildCase {
        name: "theorem_root_is_file",
        entries: &[Entry::File("theorems", b"x")],
        theorem_count: 0,
        directives: &[],
    },
];
/// Creates a case below the caller-owned directory capability.
///
/// # Errors
/// Returns the first directory or file creation error.
pub fn materialize(case: &BuildCase, root: &Dir) -> io::Result<()> {
    for entry in case.entries {
        match entry {
            Entry::Directory(path) => root.create_dir_all(path)?,
            #[cfg(unix)]
            Entry::Symlink(path, target) => root.symlink(target, path)?,
            Entry::File(path, contents) => {
                if let Some(parent) = camino::Utf8Path::new(path).parent() {
                    root.create_dir_all(parent)?;
                }
                root.write(path, contents)?;
            }
        }
    }
    Ok(())
}
