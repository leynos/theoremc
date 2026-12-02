//! The protected-input binding kernel.
//!
//! Every declaration in a command specification must bind to exactly one value
//! in the request's channel, and every channel value must be claimed. The
//! kernel checks duplicate declarations, missing values, and extra values in
//! that order and returns either the declaration-to-channel index map or the
//! first genuine witness. `verus/protected_binding.rs` mirrors the marked
//! bodies and proves the soundness, completeness, and witness properties.

use thiserror::Error;

use crate::protected::{ProtectedInputDeclaration, ProtectedInputName, ProtectedInputRef};

/// A binding failure stated in public names and positions.
///
/// The fault carries no protected value and no channel reference that could
/// retrieve one.
///
/// # Examples
///
/// ```
/// use theoremc_runner::{BindingFault, ProtectedInputName};
///
/// let fault = BindingFault::Missing { name: ProtectedInputName::new("token") };
/// assert!(fault.to_string().contains("token"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum BindingFault {
    /// Two declarations name the same reference.
    #[error("protected input '{name}' is declared more than once")]
    DuplicateDeclared {
        /// The duplicated declaration's public name.
        name: ProtectedInputName,
    },
    /// A declaration has no supplied value.
    #[error("protected input '{name}' has no supplied value")]
    Missing {
        /// The unbound declaration's public name.
        name: ProtectedInputName,
    },
    /// The channel supplies a value no declaration claims.
    #[error("protected input at position {position} is not declared")]
    Extra {
        /// The channel position of the unclaimed value.
        position: usize,
    },
}

/// The kernel's fault, stated as declaration or channel positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KernelFault {
    /// Declarations at `first` and `second` share a reference.
    DuplicateDeclared {
        /// The earlier declaration.
        first: usize,
        /// The later declaration.
        second: usize,
    },
    /// The declaration at `index` has no supplied value.
    Missing {
        /// The unbound declaration.
        index: usize,
    },
    /// The supplied value at `index` is unclaimed.
    Extra {
        /// The unclaimed channel position.
        index: usize,
    },
}

/// Return the key at one position, which the duplicate scan compares.
fn key_at(keys: &[ProtectedInputRef], index: usize) -> Option<ProtectedInputRef> {
    // MIRROR-BEGIN protected_key_at
    keys.get(index).copied()
    // MIRROR-END protected_key_at
}

/// Find the first position in `keys` holding `key`.
fn position_of(key: ProtectedInputRef, keys: &[ProtectedInputRef]) -> Option<usize> {
    // MIRROR-BEGIN protected_position_of
    let mut index = 0;
    while index < keys.len() {
        if key_at(keys, index) == Some(key) {
            return Some(index);
        }
        index += 1;
    }
    None
    // MIRROR-END protected_position_of
}

/// Find the first supplied position holding `key`.
fn find_key(key: ProtectedInputRef, supplied: &[ProtectedInputRef]) -> Option<usize> {
    // MIRROR-BEGIN protected_find_key
    position_of(key, supplied)
    // MIRROR-END protected_find_key
}

/// Return whether `keys` contains `key`.
fn contains_key(key: ProtectedInputRef, keys: &[ProtectedInputRef]) -> bool {
    // MIRROR-BEGIN protected_contains_key
    position_of(key, keys).is_some()
    // MIRROR-END protected_contains_key
}

/// Find the first pair of declarations sharing a key.
fn find_duplicate(declared: &[ProtectedInputRef]) -> Option<(usize, usize)> {
    // MIRROR-BEGIN protected_find_duplicate
    let mut first = 0;
    while first < declared.len() {
        let mut second = first + 1;
        while second < declared.len() {
            let left = key_at(declared, first);
            let right = key_at(declared, second);
            if left == right {
                return Some((first, second));
            }
            second += 1;
        }
        first += 1;
    }
    None
    // MIRROR-END protected_find_duplicate
}

/// Bind every declaration to its first supplied position.
fn bind_each(
    declared: &[ProtectedInputRef],
    supplied: &[ProtectedInputRef],
) -> Result<Vec<usize>, usize> {
    // MIRROR-BEGIN protected_bind_each
    let mut bound: Vec<usize> = Vec::with_capacity(declared.len());
    let mut index = 0;
    while index < declared.len() {
        let key = key_at(declared, index);
        match key {
            Some(declared_key) => match find_key(declared_key, supplied) {
                Some(supplied_index) => {
                    bound.push(supplied_index);
                }
                None => return Err(index),
            },
            None => return Err(index),
        }
        index += 1;
    }
    Ok(bound)
    // MIRROR-END protected_bind_each
}

/// Find the first supplied value no declaration claims.
fn find_extra(declared: &[ProtectedInputRef], supplied: &[ProtectedInputRef]) -> Option<usize> {
    // MIRROR-BEGIN protected_find_extra
    let mut position = 0;
    while position < supplied.len() {
        let key = key_at(supplied, position);
        match key {
            Some(supplied_key) => {
                if !contains_key(supplied_key, declared) {
                    return Some(position);
                }
            }
            None => return Some(position),
        }
        position += 1;
    }
    None
    // MIRROR-END protected_find_extra
}

/// Bind every declaration to exactly one supplied value.
///
/// Returns the declaration-to-channel index map. Faults are checked in order:
/// duplicate declarations, then missing values, then extra values.
pub(crate) fn bind_keys(
    declared: &[ProtectedInputRef],
    supplied: &[ProtectedInputRef],
) -> Result<Vec<usize>, KernelFault> {
    // MIRROR-BEGIN protected_bind_keys
    if let Some((first, second)) = find_duplicate(declared) {
        return Err(KernelFault::DuplicateDeclared { first, second });
    }
    match bind_each(declared, supplied) {
        Ok(bound) => {
            if let Some(index) = find_extra(declared, supplied) {
                return Err(KernelFault::Extra { index });
            }
            Ok(bound)
        }
        Err(index) => Err(KernelFault::Missing { index }),
    }
    // MIRROR-END protected_bind_keys
}

/// Project a kernel fault onto the public names a caller may see.
pub(crate) fn project_fault(
    fault: KernelFault,
    declarations: &[ProtectedInputDeclaration],
) -> BindingFault {
    match fault {
        KernelFault::DuplicateDeclared { second, .. } => BindingFault::DuplicateDeclared {
            name: declared_name(declarations, second),
        },
        KernelFault::Missing { index } => BindingFault::Missing {
            name: declared_name(declarations, index),
        },
        KernelFault::Extra { index } => BindingFault::Extra { position: index },
    }
}

/// Return a declaration's name, or a placeholder the kernel never needs.
fn declared_name(declarations: &[ProtectedInputDeclaration], index: usize) -> ProtectedInputName {
    declarations.get(index).map_or_else(
        || ProtectedInputName::new("<unbound>"),
        |declaration| declaration.name.clone(),
    )
}

#[cfg(test)]
#[path = "binding_kernel_tests.rs"]
mod tests;
