//! Translation from `cargo_metadata`'s document to the pure snapshot.
//!
//! This is the anti-corruption layer for Cargo's JSON protocol: no other
//! module in the workspace imports `cargo_metadata` types. Translation keeps
//! only workspace members and drops every dependency package, so a document
//! produced without `--no-deps` still yields the same snapshot.

use cargo_metadata::{Metadata, PackageId as CargoPackageId};

use super::error::MetadataError;
use super::model::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};

/// Translate one parsed `cargo metadata` document.
///
/// # Errors
///
/// Returns [`MetadataError::CargoUnsupportedVersion`] when Cargo did not emit
/// `workspace_default_members`, and [`MetadataError::CargoMetadataInvalid`]
/// when a member has no package record, two members share a name, or a default
/// member is not a member.
pub(crate) fn snapshot_from_metadata(
    metadata: &Metadata,
) -> Result<WorkspaceSnapshot, MetadataError> {
    let defaults = &metadata.workspace_default_members;
    if !defaults.is_available() {
        return Err(MetadataError::CargoUnsupportedVersion);
    }
    let members = metadata
        .workspace_members
        .iter()
        .map(|id| translate_member(metadata, id))
        .collect::<Result<Vec<_>, _>>()?;
    let default_ids = defaults
        .iter()
        .map(|id| PackageId::new(id.repr.clone()))
        .collect::<Vec<_>>();
    WorkspaceSnapshot::new(metadata.workspace_root.clone(), members, &default_ids).map_err(
        |error| MetadataError::CargoMetadataInvalid {
            reason: error.to_string(),
        },
    )
}

/// Translate one member identifier into its package record.
fn translate_member(
    metadata: &Metadata,
    id: &CargoPackageId,
) -> Result<WorkspaceMember, MetadataError> {
    let package = metadata
        .packages
        .iter()
        .find(|package| package.id == *id)
        .ok_or_else(|| MetadataError::CargoMetadataInvalid {
            reason: format!("workspace member '{id}' has no package record"),
        })?;
    Ok(WorkspaceMember::new(
        PackageName::new(package.name.as_ref().to_owned()),
        package.version.clone(),
        PackageId::new(id.repr.clone()),
        package.manifest_path.clone(),
    ))
}
#[cfg(test)]
#[path = "metadata_tests.rs"]
mod tests;
