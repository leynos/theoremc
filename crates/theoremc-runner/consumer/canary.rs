//! Fresh-consumer canary: use the public API as a new dependant would.

/// Run by the consumer check: compiling and linking the calls is the point.
fn main() {
    let spec = theoremc_runner::CommandSpec::new("true", Vec::<String>::new(), ".");
    drop(spec);
}
