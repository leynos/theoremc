//! Baseline lint policy data for `lint_policy_contract`.
//!
//! The rule lists live apart from the assertions so each file stays inside the
//! 400-line limit and so a reviewer can compare the expected baseline against
//! `leynos/netsuke` without reading test logic.

/// The `leynos/netsuke` commit the baseline was read from.
pub const BASELINE_COMMIT: &str = "deec797713bd5935a35a91526aaa57032ad6e899";

/// Every Clippy rule the Netsuke baseline denies.
pub const BASELINE_CLIPPY_DENIALS: [&str; 45] = [
    // 1. hygiene
    "allow_attributes",
    "allow_attributes_without_reason",
    "blanket_clippy_restriction_lints",
    "disallowed_methods",
    "needless_pass_by_value",
    "implicit_hasher",
    "missing_assert_message",
    // 2. debugging leftovers
    "dbg_macro",
    "print_stdout",
    "print_stderr",
    // 3. panic-prone operations
    "unwrap_used",
    "expect_used",
    "indexing_slicing",
    "string_slice",
    "integer_division",
    "integer_division_remainder_used",
    "panic_in_result_fn",
    "unreachable",
    // 4. portability
    "host_endian_bytes",
    "little_endian_bytes",
    "big_endian_bytes",
    // 5. nursery idiom polish
    "let_underscore_must_use",
    "or_fun_call",
    "option_if_let_else",
    "self_named_module_files",
    "shadow_reuse",
    "shadow_same",
    "shadow_unrelated",
    "str_to_string",
    "string_lit_as_bytes",
    "try_err",
    "unneeded_field_pattern",
    "use_self",
    // 6. numerical foot-guns
    "float_arithmetic",
    "cast_possible_truncation",
    "cast_possible_wrap",
    "cast_precision_loss",
    "lossy_float_literal",
    // 7. API ergonomics
    "missing_const_for_fn",
    "must_use_candidate",
    "unused_async",
    "missing_docs_in_private_items",
    // 8. error handling
    "missing_panics_doc",
    "error_impl_error",
    "result_large_err",
];

/// The Clippy category each baseline denial is declared with.
///
/// The categories are taken from the `declare_clippy_lint!` declarations in
/// Clippy 1.89 (`rust-1.89.0`, `clippy_lints/src`). Cargo's `clippy::all`
/// contains the `correctness`, `suspicious`, `style`, `complexity` and `perf`
/// categories, and every other group contains the category of the same name.
/// A group only applies to the lints it contains, so the contract must not let
/// `pedantic` outrank a `restriction` denial such as `dbg_macro`.
pub const BASELINE_CLIPPY_CATEGORIES: [(&str, &str); 45] = [
    ("allow_attributes", "restriction"),
    ("allow_attributes_without_reason", "restriction"),
    ("blanket_clippy_restriction_lints", "suspicious"),
    ("disallowed_methods", "style"),
    ("needless_pass_by_value", "pedantic"),
    ("implicit_hasher", "pedantic"),
    ("missing_assert_message", "restriction"),
    ("dbg_macro", "restriction"),
    ("print_stdout", "restriction"),
    ("print_stderr", "restriction"),
    ("unwrap_used", "restriction"),
    ("expect_used", "restriction"),
    ("indexing_slicing", "restriction"),
    ("string_slice", "restriction"),
    ("integer_division", "restriction"),
    ("integer_division_remainder_used", "restriction"),
    ("panic_in_result_fn", "restriction"),
    ("unreachable", "restriction"),
    ("host_endian_bytes", "restriction"),
    ("little_endian_bytes", "restriction"),
    ("big_endian_bytes", "restriction"),
    ("let_underscore_must_use", "restriction"),
    ("or_fun_call", "nursery"),
    ("option_if_let_else", "nursery"),
    ("self_named_module_files", "restriction"),
    ("shadow_reuse", "restriction"),
    ("shadow_same", "restriction"),
    ("shadow_unrelated", "restriction"),
    ("str_to_string", "restriction"),
    ("string_lit_as_bytes", "nursery"),
    ("try_err", "restriction"),
    ("unneeded_field_pattern", "restriction"),
    ("use_self", "nursery"),
    ("float_arithmetic", "restriction"),
    ("cast_possible_truncation", "pedantic"),
    ("cast_possible_wrap", "pedantic"),
    ("cast_precision_loss", "pedantic"),
    ("lossy_float_literal", "restriction"),
    ("missing_const_for_fn", "nursery"),
    ("must_use_candidate", "pedantic"),
    ("unused_async", "pedantic"),
    ("missing_docs_in_private_items", "restriction"),
    ("missing_panics_doc", "pedantic"),
    ("error_impl_error", "restriction"),
    ("result_large_err", "perf"),
];

/// Returns the Clippy groups that contain `lint`.
///
/// A lint outside the baseline has no modelled membership, so the result is
/// empty and no group is treated as containing it. That errs toward missing an
/// override for an unmodelled lint rather than inventing one.
pub fn clippy_groups(lint: &str) -> Vec<&'static str> {
    BASELINE_CLIPPY_CATEGORIES
        .iter()
        .find(|(name, _)| *name == lint)
        .map_or_else(Vec::new, |(_, category)| match *category {
            group @ ("correctness" | "suspicious" | "style" | "complexity" | "perf") => {
                vec![group, "all"]
            }
            group => vec![group],
        })
}

/// Every Rust rule the Netsuke baseline denies.
pub const BASELINE_RUST_DENIALS: [&str; 3] =
    ["unknown_lints", "renamed_and_removed_lints", "missing_docs"];

/// Every rustdoc rule the Netsuke baseline denies.
pub const BASELINE_RUSTDOC_DENIALS: [&str; 7] = [
    "missing_crate_level_docs",
    "broken_intra_doc_links",
    "private_intra_doc_links",
    "bare_urls",
    "invalid_html_tags",
    "invalid_codeblock_attributes",
    "unescaped_backticks",
];

/// Returns the rustdoc groups that contain `lint`.
///
/// Every baseline rustdoc denial is a member of `rustdoc::all`, so a
/// higher-priority `all` allowance would disable it even though the explicit
/// denial remains in the manifest.
pub fn rustdoc_groups(lint: &str) -> Vec<&'static str> {
    if BASELINE_RUSTDOC_DENIALS.contains(&lint) {
        vec!["all"]
    } else {
        Vec::new()
    }
}

/// The `check-cfg` values the manifest must declare, in order.
pub const BASELINE_CHECK_CFG: [&str; 2] = ["cfg(kani)", "cfg(dylint_lib, values(any()))"];

/// Every environment method the Clippy configuration disallows.
pub const BASELINE_DISALLOWED_METHODS: [&str; 7] = [
    "std::env::var",
    "std::env::var_os",
    "std::env::vars",
    "std::env::vars_os",
    "std::env::set_var",
    "std::env::remove_var",
    "std::env::set_current_dir",
];

/// Every workspace package the contract expects `cargo metadata` to report.
pub const WORKSPACE_PACKAGES: [&str; 6] = [
    "theoremc",
    "cargo-theorem",
    "test-helpers",
    "theoremc-build-support",
    "theoremc-core",
    "theoremc-macros",
];
