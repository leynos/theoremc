//! The provider trait and its derived capability set.

use super::descriptor::{BackendDescriptor, Capability, CapabilitySet};
use super::execution::BackendExecution;
use super::lifecycle::BackendLifecycle;
use super::replay::BackendReplay;

/// One proof backend.
pub trait BackendProvider: Send + Sync {
    /// Return the provider's declared descriptor.
    fn descriptor(&self) -> &BackendDescriptor;

    /// Return the lifecycle object.
    fn lifecycle(&self) -> &dyn BackendLifecycle;

    /// Return the execution object when the provider can run proofs.
    fn execution(&self) -> Option<&dyn BackendExecution>;

    /// Return the replay object when the provider can replay failures.
    fn replay(&self) -> Option<&dyn BackendReplay>;

    /// Return the declared capabilities plus the derived replay capability.
    #[must_use]
    fn capabilities(&self) -> CapabilitySet {
        let mut capabilities = self.descriptor().capabilities.clone();
        if self.replay().is_some() {
            capabilities.insert(Capability::Replay);
        } else {
            capabilities.remove(Capability::Replay);
        }
        capabilities
    }
}
