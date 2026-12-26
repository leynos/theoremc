//! Fresh-consumer canary: use the public API as a new dependant would.

// A theorem file is read from the dependant's own crate, which the canary does
// not have, so this names the crate without expanding its macro.
use theoremc_macros as _;

/// Run by the consumer check: compiling and linking it is the point.
fn main() {}
