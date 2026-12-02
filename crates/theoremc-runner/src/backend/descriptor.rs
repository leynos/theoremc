//! Backend capability descriptors.
//!
//! A descriptor declares what a provider offers, so callers never infer a
//! capability from a backend name. `Replay` is derived from the provider's
//! replay object rather than declared, so a provider cannot advertise a
//! capability it does not implement.

use std::collections::BTreeSet;

use super::identity::{BackendId, HostTarget, ToolchainName};

/// One capability a backend may offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Capability {
    /// Plan and perform an installation.
    Install,
    /// Plan and perform post-install preparation.
    Preparation,
    /// Execute a theorem suite.
    SuiteExecution,
    /// Execute one raw proof file.
    ProofFileExecution,
    /// Replay a failed proof.
    Replay,
}

/// A set of declared capabilities.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{Capability, CapabilitySet};
///
/// let mut set = CapabilitySet::new();
/// set.insert(Capability::Install);
/// assert!(set.contains(Capability::Install));
/// assert!(!set.contains(Capability::Replay));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapabilitySet {
    /// The declared capabilities.
    capabilities: BTreeSet<Capability>,
}

impl CapabilitySet {
    /// Start an empty set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one capability.
    pub fn insert(&mut self, capability: Capability) {
        self.capabilities.insert(capability);
    }

    /// Remove one capability.
    pub fn remove(&mut self, capability: Capability) {
        self.capabilities.remove(&capability);
    }

    /// Return whether the set contains a capability.
    #[must_use]
    pub fn contains(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }

    /// Iterate over the declared capabilities in stable order.
    pub fn iter(&self) -> impl Iterator<Item = Capability> + '_ {
        self.capabilities.iter().copied()
    }

    /// Return whether no capability is declared.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.capabilities.is_empty()
    }
}

/// What a backend offers on this host.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{BackendDescriptor, BackendId, Capability, CapabilitySet};
///
/// let mut capabilities = CapabilitySet::new();
/// capabilities.insert(Capability::ProofFileExecution);
/// let descriptor = BackendDescriptor::new(BackendId::new("fake"), "Fake", capabilities);
/// assert_eq!(descriptor.id.as_str(), "fake");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackendDescriptor {
    /// The backend's stable identifier.
    pub id: BackendId,
    /// The name shown to a human.
    pub display_name: String,
    /// What the backend declares it can do.
    pub capabilities: CapabilitySet,
    /// The hosts the backend supports; empty means every host.
    pub supported_hosts: Vec<HostTarget>,
    /// The Rust toolchain the backend requires, when it names one.
    pub required_toolchain: Option<ToolchainName>,
}

impl BackendDescriptor {
    /// Build a descriptor that supports every host.
    #[must_use]
    pub fn new(
        id: BackendId,
        display_name: impl Into<String>,
        capabilities: CapabilitySet,
    ) -> Self {
        Self {
            id,
            display_name: display_name.into(),
            capabilities,
            supported_hosts: Vec::new(),
            required_toolchain: None,
        }
    }

    /// Restrict the descriptor to the supplied hosts.
    #[must_use]
    pub fn with_supported_hosts(mut self, hosts: Vec<HostTarget>) -> Self {
        self.supported_hosts = hosts;
        self
    }

    /// Record the Rust toolchain the backend requires.
    #[must_use]
    pub fn with_required_toolchain(mut self, toolchain: ToolchainName) -> Self {
        self.required_toolchain = Some(toolchain);
        self
    }

    /// Return whether the backend supports a host.
    #[must_use]
    pub fn supports(&self, host: &HostTarget) -> bool {
        self.supported_hosts.is_empty() || self.supported_hosts.contains(host)
    }
}

#[cfg(test)]
#[path = "descriptor_tests.rs"]
mod tests;
