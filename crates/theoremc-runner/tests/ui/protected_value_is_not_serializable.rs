//! A protected value must not be serializable.

use theoremc_runner::ProtectedValue;

fn assert_serializable<T: serde::Serialize>() {}

fn main() {
    assert_serializable::<ProtectedValue>();
}
