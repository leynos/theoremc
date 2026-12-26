//! Fresh-consumer canary: use the public API as a new dependant would.

// A theorem file is read from the dependant's own crate, which the canary does
// not have, so this names the macro without expanding it.
use theoremc_macros::theorem_file as _;

/// Run by the consumer check: compiling and linking the calls is the point.
fn main() {}
