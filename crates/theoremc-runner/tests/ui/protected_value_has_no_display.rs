//! A protected value must not be printable.

use theoremc_runner::ProtectedValue;

fn main() {
    let value = ProtectedValue::new(b"secret".to_vec());
    println!("{value}");
}
