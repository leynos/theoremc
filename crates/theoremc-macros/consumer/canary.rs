//! Fresh-consumer canary: use the public API as a new dependant would.

// A theorem file is read from the dependant's own crate, which the canary does
// not have, so this names the macro without expanding it. Naming it is what
// fails the check if the public macro is renamed or removed.
#[expect(
    unused_imports,
    reason = "the canary names the public macro and cannot expand it"
)]
use theoremc_macros::theorem_file as _;

/// Run by the consumer check: compiling and linking it is the point.
fn main() {}
