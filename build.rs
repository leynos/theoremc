//! Generates the theorem suite through the shared Cargo boundary.
fn main() {
    theoremc_build::emit_suite_from_env_or_exit();
}
