//! Tests for capability sets and backend descriptors.

use rstest::rstest;

use super::{BackendDescriptor, Capability, CapabilitySet};
use crate::backend::{BackendId, HostTarget, ToolchainName};

/// Build an empty capability set.
fn empty_capabilities() -> CapabilitySet {
    CapabilitySet::new()
}

/// Build a descriptor with no capabilities and no host restriction.
fn descriptor(id: &str) -> BackendDescriptor {
    BackendDescriptor::new(BackendId::new(id), "Fake", empty_capabilities())
}

/// Build the host list one table case declares.
fn hosts(names: &[&str]) -> Vec<HostTarget> {
    names.iter().map(|name| HostTarget::new(*name)).collect()
}

#[test]
fn a_new_capability_set_declares_nothing() {
    let set = CapabilitySet::new();
    assert!(set.is_empty(), "a new set must declare no capability");
    assert!(
        !set.contains(Capability::Install),
        "a new set must not contain an undeclared capability"
    );
    assert_eq!(
        set.iter().count(),
        0,
        "a new set must iterate over no capability"
    );
}

#[test]
fn inserted_capabilities_are_contained_and_iterate_in_stable_order() {
    let mut set = CapabilitySet::new();
    set.insert(Capability::Replay);
    set.insert(Capability::Install);
    set.insert(Capability::SuiteExecution);

    assert!(!set.is_empty(), "an inserted set must not be empty");
    assert!(
        set.contains(Capability::Replay),
        "every inserted capability must be contained"
    );
    assert!(
        set.contains(Capability::Install),
        "every inserted capability must be contained"
    );
    assert!(
        !set.contains(Capability::ProofFileExecution),
        "an uninserted capability must not be contained"
    );
    let declared: Vec<Capability> = set.iter().collect();
    assert_eq!(
        declared,
        vec![
            Capability::Install,
            Capability::SuiteExecution,
            Capability::Replay
        ],
        "iteration must follow the capability declaration order"
    );
}

#[test]
fn duplicating_a_capability_keeps_one_entry() {
    let mut set = CapabilitySet::new();
    set.insert(Capability::Install);
    set.insert(Capability::Install);
    assert_eq!(
        set.iter().count(),
        1,
        "a repeated insert must not duplicate the capability"
    );
}

#[test]
fn a_new_descriptor_supports_every_host_and_names_no_toolchain() {
    let descriptor = descriptor("fake");
    assert_eq!(descriptor.id.as_str(), "fake", "the id must be kept");
    assert_eq!(
        descriptor.display_name, "Fake",
        "the display name must be kept"
    );
    assert!(
        descriptor.capabilities.is_empty(),
        "the descriptor must start with no capability"
    );
    assert!(
        descriptor.supported_hosts.is_empty(),
        "the descriptor must start unrestricted"
    );
    assert_eq!(
        descriptor.required_toolchain, None,
        "the descriptor must start with no required toolchain"
    );
    assert!(
        descriptor.supports(&HostTarget::new("arm64-macos")),
        "an unrestricted descriptor must support any host"
    );
}

#[rstest]
#[case::unrestricted(&[], "x86-linux", true)]
#[case::listed(&["x86-linux"], "x86-linux", true)]
#[case::unlisted(&["x86-linux"], "arm64-macos", false)]
fn support_follows_the_declared_hosts(
    #[case] restricted: &[&str],
    #[case] probe: &str,
    #[case] expected: bool,
) {
    let descriptor = descriptor("fake").with_supported_hosts(hosts(restricted));
    assert_eq!(
        descriptor.supported_hosts,
        hosts(restricted),
        "with_supported_hosts must keep the supplied hosts"
    );
    assert_eq!(
        descriptor.supports(&HostTarget::new(probe)),
        expected,
        "support must follow the declared hosts: {restricted:?}"
    );
}

#[test]
fn a_descriptor_records_its_required_toolchain() {
    let descriptor = descriptor("fake").with_required_toolchain(ToolchainName::new("rust-1.89"));
    assert_eq!(
        descriptor.required_toolchain,
        Some(ToolchainName::new("rust-1.89")),
        "with_required_toolchain must record the toolchain"
    );
}
