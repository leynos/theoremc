//! Exercises discovery from an external consumer.
fn main() -> Result<(), Box<dyn std::error::Error>> {
 let root = cap_std::fs_utf8::Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"),cap_std::ambient_authority())?;
 theoremc_build::prepare_suite(&root)?;
 Ok(())
}
