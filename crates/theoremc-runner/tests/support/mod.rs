//! Shared helpers for the runner's integration tests.

/// Unwrap a fixture result, failing the test with its context.
pub fn fixture<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{context}: {error}"),
    }
}
