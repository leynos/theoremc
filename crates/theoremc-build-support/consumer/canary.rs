//! Fresh-consumer canary: use the public API as a new dependant would.

use camino::Utf8Path;

/// Run by the consumer check: compiling and linking the calls is the point.
fn main() {
    let result = theoremc_build_support::discover_theorem_inputs(Utf8Path::new(env!("CARGO_MANIFEST_DIR")));
    assert!(result.is_ok(), "a crate with no theorems must be discoverable: {result:?}");
}
