//! Fresh-consumer canary: use the public API as a new dependant would.

fn main() {
    let spec = theoremc_runner::CommandSpec::new("true", Vec::<String>::new(), ".");
    drop(spec);
}
