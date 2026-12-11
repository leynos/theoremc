//! Protected inputs: declarations, values, and the binding channel.
//!
//! A command never receives a secret through its argument vector. A provider
//! declares a protected input by public name and opaque reference, and the
//! caller supplies the value through a [`ProtectedInputChannel`]. The runner
//! binds declarations to channel entries before it starts a process, and a
//! value's bytes are never rendered, logged, or serialized.

use std::{collections::BTreeMap, collections::btree_map::Entry, fmt};

use thiserror::Error;

/// The public name of a protected input.
///
/// The name appears in declarations, diagnostics, and recorded commands; the
/// value it identifies never does.
///
/// # Examples
///
/// ```
/// use theoremc_runner::ProtectedInputName;
///
/// let name = ProtectedInputName::new("token");
/// assert_eq!(name.as_str(), "token");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtectedInputName(String);

impl ProtectedInputName {
    /// Build a name from its text.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Return the name's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProtectedInputName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<&str> for ProtectedInputName {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl AsRef<str> for ProtectedInputName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// An opaque, non-redeemable reference that binds a declaration to a channel
/// entry.
///
/// A reference is a lookup key, not a capability: it cannot retrieve a value
/// outside the channel that holds it, and it is never a secret.
///
/// # Examples
///
/// ```
/// use theoremc_runner::ProtectedInputRef;
///
/// assert_eq!(ProtectedInputRef::new(7), ProtectedInputRef::new(7));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProtectedInputRef(u64);

impl ProtectedInputRef {
    /// Build a reference from its numeric token.
    #[must_use]
    pub const fn new(token: u64) -> Self {
        Self(token)
    }
}

/// One protected value, retained for a channel and never rendered.
///
/// The type deliberately implements neither `Clone`, `Display`, nor any
/// serialization trait, and its `Debug` output is redacted.
///
/// # Examples
///
/// ```
/// use theoremc_runner::ProtectedValue;
///
/// let value = ProtectedValue::new(b"secret".to_vec());
/// assert_eq!(format!("{value:?}"), "ProtectedValue { bytes: \"<redacted>\" }");
/// ```
pub struct ProtectedValue {
    /// The protected bytes.
    bytes: Vec<u8>,
}

impl ProtectedValue {
    /// Wrap the bytes a provider declared as protected.
    #[must_use]
    pub const fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// Return the value's byte length.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Return whether the value has no bytes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl fmt::Debug for ProtectedValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProtectedValue")
            .field("bytes", &"<redacted>")
            .finish()
    }
}

/// How a protected value reaches the child.
///
/// # Examples
///
/// ```
/// use theoremc_runner::DeliveryMode;
///
/// assert_eq!(DeliveryMode::Stdin, DeliveryMode::Stdin);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeliveryMode {
    /// Deliver the value over the child's standard input.
    Stdin,
}

/// One declaration of a protected input in a command specification.
///
/// # Examples
///
/// ```
/// use theoremc_runner::{
///     DeliveryMode, ProtectedInputDeclaration, ProtectedInputName, ProtectedInputRef,
/// };
///
/// let declaration = ProtectedInputDeclaration::new(
///     ProtectedInputName::new("token"),
///     ProtectedInputRef::new(1),
///     DeliveryMode::Stdin,
/// );
/// assert_eq!(declaration.name.as_str(), "token");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProtectedInputDeclaration {
    /// The public name of the input.
    pub name: ProtectedInputName,
    /// The reference the request's channel must supply.
    pub input_ref: ProtectedInputRef,
    /// How the value reaches the child.
    pub delivery: DeliveryMode,
}

impl ProtectedInputDeclaration {
    /// Build a declaration.
    #[must_use]
    pub const fn new(
        name: ProtectedInputName,
        input_ref: ProtectedInputRef,
        delivery: DeliveryMode,
    ) -> Self {
        Self {
            name,
            input_ref,
            delivery,
        }
    }
}

/// The values a request supplies for its declared protected inputs.
///
/// The channel is a map, so a reference can be bound once. Its `Debug` output
/// reports only how many values it holds.
///
/// # Examples
///
/// ```
/// use theoremc_runner::{ProtectedInputChannel, ProtectedInputRef, ProtectedValue};
///
/// let mut channel = ProtectedInputChannel::new();
/// channel
///     .insert(ProtectedInputRef::new(1), ProtectedValue::new(vec![1]))
///     .expect("the first insert must succeed");
/// assert_eq!(format!("{channel:?}"), "ProtectedInputChannel { inputs: 1 }");
/// ```
#[derive(Default)]
pub struct ProtectedInputChannel {
    /// The bound values, keyed by reference.
    values: BTreeMap<ProtectedInputRef, ProtectedValue>,
}

impl ProtectedInputChannel {
    /// Start an empty channel.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind one reference to its value, rejecting a repeated reference.
    ///
    /// # Errors
    ///
    /// Returns [`ChannelError::DuplicateReference`] when the reference is
    /// already bound; the original value is left in place.
    pub fn insert(
        &mut self,
        input_ref: ProtectedInputRef,
        value: ProtectedValue,
    ) -> Result<(), ChannelError> {
        match self.values.entry(input_ref) {
            Entry::Occupied(_) => Err(ChannelError::DuplicateReference { input_ref }),
            Entry::Vacant(entry) => {
                entry.insert(value);
                Ok(())
            }
        }
    }

    /// Return every bound reference, in order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = ProtectedInputRef> + '_ {
        self.values.keys().copied()
    }

    /// Return how many values the channel holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Return whether the channel holds no values.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

impl fmt::Debug for ProtectedInputChannel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProtectedInputChannel")
            .field("inputs", &self.values.len())
            .finish()
    }
}

/// Why a protected-input channel rejected an insertion.
///
/// # Examples
///
/// ```
/// use theoremc_runner::{ChannelError, ProtectedInputRef};
///
/// let error = ChannelError::DuplicateReference {
///     input_ref: ProtectedInputRef::new(3),
/// };
/// assert!(error.to_string().contains("already bound"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ChannelError {
    /// The reference already has a value.
    #[error("protected input reference {input_ref:?} is already bound")]
    DuplicateReference {
        /// The repeated reference.
        input_ref: ProtectedInputRef,
    },
}

#[cfg(test)]
#[path = "redaction_tests.rs"]
mod redaction_tests;

#[cfg(test)]
#[path = "protected_tests.rs"]
mod tests;
