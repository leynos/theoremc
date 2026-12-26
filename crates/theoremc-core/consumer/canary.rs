//! Fresh-consumer canary: use the public API as a new dependant would.

/// Run by the consumer check: compiling and linking the calls is the point.
fn main() {
    let hash = theoremc_core::mangle::hash12("canary");
    assert_eq!(hash.len(), 12, "the hash must have twelve characters: {hash}");
}
