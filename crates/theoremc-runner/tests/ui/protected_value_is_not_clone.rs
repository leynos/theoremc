//! A protected value must not be cloneable.

use theoremc_runner::ProtectedValue;

fn main() {
    let value = ProtectedValue::new(b"secret".to_vec());
    let _copy = value.clone();
}
