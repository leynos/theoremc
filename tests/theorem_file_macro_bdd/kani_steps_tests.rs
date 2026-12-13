//! Tests for the required-Kani policy input the BDD steps read.
//!
//! The policy itself lives in [`super::super::cargo_runner`] and is covered by
//! `kani_policy_tests`. What is tested here is the seam: the steps must read
//! only `THEOREMC_REQUIRE_KANI`, and the injected form must decide without the
//! real environment, so no test mutates the process.

use std::ffi::OsString;

use super::read_require_kani;

/// The reader is asked for exactly the required-Kani variable.
///
/// A seam that read a different name would silently make every requirement
/// invisible, so the test records the name it is given.
#[test]
fn the_reader_asks_for_the_required_kani_variable() {
    let asked = std::cell::RefCell::new(Vec::new());
    let read = |variable: &str| {
        asked.borrow_mut().push(variable.to_owned());
        None
    };

    let value = read_require_kani(read);

    assert!(value.is_none(), "an absent variable must stay absent");
    assert_eq!(
        asked.into_inner(),
        vec![super::REQUIRE_KANI_VARIABLE.to_owned()],
        "the reader must ask only for THEOREMC_REQUIRE_KANI",
    );
}

/// The injected value is returned unchanged, without normalizing it.
///
/// Only the cargo-runner policy may interpret the value; a seam that trimmed or
/// lowercased it here would change what `=1` means.
#[test]
fn the_reader_returns_the_injected_value_unchanged() {
    let read = |_variable: &str| Some(OsString::from(" 1 "));

    let value = read_require_kani(read);

    assert_eq!(
        value,
        Some(OsString::from(" 1 ")),
        "the seam must not normalize the value before the policy sees it",
    );
}
