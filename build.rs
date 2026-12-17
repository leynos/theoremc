//! Cargo build-script adapter for theoremc build support.
//!
//! It creates a `BuildScriptContext` from Cargo's own environment and passes
//! it to `prepare_build_script`, then emits the cfg and rerun directives the
//! preparation reports.

fn main() -> Result<(), theoremc_build_support::BuildScriptError> {
    let context = theoremc_build_support::BuildScriptContext::from_cargo_env()?;
    let build_output = theoremc_build_support::prepare_build_script(&context)?;

    println!("cargo::rustc-check-cfg=cfg(theoremc_has_theorems)");
    if build_output.has_theorems() {
        println!("cargo::rustc-cfg=theoremc_has_theorems");
    }
    for path in build_output.rerun_paths() {
        println!("cargo::rerun-if-changed={}", path.as_str());
    }

    Ok(())
}
