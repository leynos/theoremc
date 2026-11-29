//! Behavioural bindings for workspace and package selection.
//!
//! A scenario-scoped fixture carries the fixture workspace, the resolved
//! selection, and the last diagnostic between steps. Each step mutates or
//! reads that state, so the feature text stays declarative.

#[expect(
    dead_code,
    reason = "the shared fixture module offers helpers that only the plain integration binary uses"
)]
#[path = "common/workspace_fixture.rs"]
mod workspace_fixture;

use camino::Utf8PathBuf;
use cargo_theorem::diagnostic::Diagnostic;
use cargo_theorem::workspace::{
    ManifestAnchor, PackageSpec, ResolutionInput, ResolvedSelection, SelectionRequest,
    WorkspaceSelectorArgs,
};
use clap::{Args, FromArgMatches};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};
use workspace_fixture::{ResolveResult, WorkspaceFixture, resolve_input, selected_names};

/// State shared by the steps of one scenario.
#[derive(Default)]
struct SelectionState {
    /// The virtual workspace fixture.
    fixture: Option<WorkspaceFixture>,
    /// An unrelated directory used as the start directory.
    unrelated: Option<WorkspaceFixture>,
    /// The successful resolution, when one was made.
    resolved: Option<ResolvedSelection>,
    /// The diagnostic of a failed resolution or single-target check.
    diagnostic: Option<Diagnostic>,
    /// The fixture tree before resolution.
    tree_before: Option<Vec<(Utf8PathBuf, Vec<u8>)>>,
}

/// The scenario-scoped state fixture.
#[fixture]
fn state() -> SelectionState {
    SelectionState::default()
}

/// Return the scenario's workspace fixture.
fn fixture(state: &SelectionState) -> Result<&WorkspaceFixture, String> {
    state
        .fixture
        .as_ref()
        .ok_or_else(|| String::from("the scenario has no workspace fixture"))
}

/// Record the pre-resolution tree and store the outcome.
fn store_result(state: &mut SelectionState, result: ResolveResult) {
    match result {
        Ok(resolved) => {
            state.resolved = Some(resolved);
            state.diagnostic = None;
        }
        Err(error) => {
            state.diagnostic = Some(error.diagnostic());
            state.resolved = None;
        }
    }
}

/// Resolve from a start directory with one request.
fn resolve_from(
    state: &mut SelectionState,
    start_dir: &camino::Utf8Path,
    request: SelectionRequest,
) {
    let input = ResolutionInput::new(
        ManifestAnchor::Discover {
            start_dir: start_dir.to_path_buf(),
        },
        request,
    );
    store_result(state, resolve_input(&input));
}

#[given("the virtual workspace fixture")]
fn given_the_virtual_workspace_fixture(state: &mut SelectionState) -> Result<(), String> {
    state.fixture = Some(WorkspaceFixture::virtual_workspace().map_err(|error| error.to_string())?);
    Ok(())
}

#[when("packages are resolved from the workspace root without selectors")]
fn when_resolved_from_the_root(state: &mut SelectionState) -> Result<(), String> {
    let root = fixture(state)?.root().to_path_buf();
    state.tree_before = Some(
        fixture(state)?
            .snapshot_tree()
            .map_err(|error| error.to_string())?,
    );
    resolve_from(state, &root, SelectionRequest::Default);
    Ok(())
}

#[when("packages are resolved from an unrelated directory with manifest \"{manifest}\"")]
fn when_resolved_with_manifest(state: &mut SelectionState, manifest: String) -> Result<(), String> {
    let unrelated = WorkspaceFixture::empty().map_err(|error| error.to_string())?;
    let manifest_path = fixture(state)?.root().join(manifest);
    let input = ResolutionInput::new(
        ManifestAnchor::Explicit {
            start_dir: unrelated.root().to_path_buf(),
            manifest_path,
        },
        SelectionRequest::Default,
    );
    state.tree_before = Some(
        fixture(state)?
            .snapshot_tree()
            .map_err(|error| error.to_string())?,
    );
    state.unrelated = Some(unrelated);
    store_result(state, resolve_input(&input));
    Ok(())
}

#[when("packages are resolved with \"{selectors}\"")]
fn when_resolved_with_selectors(
    state: &mut SelectionState,
    selectors: String,
) -> Result<(), String> {
    let command = WorkspaceSelectorArgs::augment_args(clap::Command::new("test"));
    let mut argv = vec![String::from("test")];
    argv.extend(selectors.split_whitespace().map(String::from));
    let matches = command
        .try_get_matches_from(argv)
        .map_err(|error| error.to_string())?;
    let parsed =
        WorkspaceSelectorArgs::from_arg_matches(&matches).map_err(|error| error.to_string())?;
    let input = parsed
        .into_input(fixture(state)?.root().to_path_buf())
        .map_err(|error| error.to_string())?;
    state.tree_before = Some(
        fixture(state)?
            .snapshot_tree()
            .map_err(|error| error.to_string())?,
    );
    store_result(state, resolve_input(&input));
    Ok(())
}

#[when("exactly one package is required from the workspace root without selectors")]
fn when_exactly_one_package_is_required(state: &mut SelectionState) -> Result<(), String> {
    let root = fixture(state)?.root().to_path_buf();
    let result = resolve_input(&ResolutionInput::new(
        ManifestAnchor::Discover { start_dir: root },
        SelectionRequest::Default,
    ));
    let resolved = result.map_err(|error| error.to_string())?;
    let error = resolved
        .selection()
        .require_single()
        .err()
        .ok_or_else(|| String::from("two default members must be ambiguous"))?;
    state.diagnostic = Some(error.diagnostic());
    state.resolved = None;
    Ok(())
}

#[then("the selected packages are \"{expected}\"")]
fn then_the_selected_packages_are(state: &SelectionState, expected: String) -> Result<(), String> {
    let resolved = state
        .resolved
        .as_ref()
        .ok_or_else(|| String::from("the scenario has no resolved selection"))?;
    let actual = selected_names(resolved).join(", ");
    if actual == expected {
        return Ok(());
    }
    Err(format!("expected {expected:?}, got {actual:?}"))
}

#[then("the explicit manifest selects \"{expected}\"")]
fn then_the_explicit_manifest_selects(
    state: &SelectionState,
    expected: String,
) -> Result<(), String> {
    then_the_selected_packages_are(state, expected)
}

#[then("the workspace root is the fixture root")]
fn then_the_workspace_root_is_the_fixture_root(state: &SelectionState) -> Result<(), String> {
    let resolved = state
        .resolved
        .as_ref()
        .ok_or_else(|| String::from("the scenario has no resolved selection"))?;
    if resolved.workspace_root() == fixture(state)?.root() {
        return Ok(());
    }
    Err(format!(
        "expected workspace root {:?}, got {:?}",
        fixture(state)?.root(),
        resolved.workspace_root()
    ))
}

#[then("the selected package \"{package}\" has version \"{version}\"")]
fn then_the_selected_package_has_version(
    state: &SelectionState,
    package: String,
    version: String,
) -> Result<(), String> {
    let resolved = state
        .resolved
        .as_ref()
        .ok_or_else(|| String::from("the scenario has no resolved selection"))?;
    let spec = PackageSpec::parse(&package).map_err(|error| error.to_string())?;
    let member = resolved
        .selection()
        .members()
        .iter()
        .find(|member| spec.matches(member))
        .ok_or_else(|| format!("package {package:?} is not selected"))?;
    let actual = member.version().to_string();
    if actual == version {
        return Ok(());
    }
    Err(format!("expected {package} at {version}, got {actual}"))
}

#[then("resolution fails with code \"{code}\" and class \"{class}\"")]
fn then_resolution_fails(
    state: &SelectionState,
    code: String,
    class: String,
) -> Result<(), String> {
    let diagnostic = state
        .diagnostic
        .as_ref()
        .ok_or_else(|| String::from("the scenario has no diagnostic"))?;
    if diagnostic.code.as_str() != code {
        return Err(format!(
            "expected code {code}, got {}",
            diagnostic.code.as_str()
        ));
    }
    let actual = diagnostic.code.class().as_str();
    if actual == class {
        return Ok(());
    }
    Err(format!("expected class {class}, got {actual}"))
}

#[then("the valid values are \"{values}\"")]
fn then_the_valid_values_are(state: &SelectionState, values: String) -> Result<(), String> {
    let diagnostic = state
        .diagnostic
        .as_ref()
        .ok_or_else(|| String::from("the scenario has no diagnostic"))?;
    let actual = diagnostic.valid_values.join(", ");
    if actual == values {
        return Ok(());
    }
    Err(format!("expected {values:?}, got {actual:?}"))
}

#[then("the suggestions are \"{suggestions}\"")]
fn then_the_suggestions_are(state: &SelectionState, suggestions: String) -> Result<(), String> {
    let diagnostic = state
        .diagnostic
        .as_ref()
        .ok_or_else(|| String::from("the scenario has no diagnostic"))?;
    let actual = diagnostic
        .arguments
        .get("suggestions")
        .and_then(serde_json::Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(serde_json::Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    if actual == suggestions {
        return Ok(());
    }
    Err(format!("expected {suggestions:?}, got {actual:?}"))
}

#[then("the fixture file tree is unchanged")]
fn then_the_file_tree_is_unchanged(state: &SelectionState) -> Result<(), String> {
    let before = state
        .tree_before
        .as_ref()
        .ok_or_else(|| String::from("the scenario has no pre-resolution tree"))?;
    let after = fixture(state)?
        .snapshot_tree()
        .map_err(|error| error.to_string())?;
    if before == &after {
        return Ok(());
    }
    Err(String::from("resolution changed the fixture file tree"))
}

#[then("no \"{name}\" file exists in the fixture")]
fn then_no_file_exists(state: &SelectionState, name: String) -> Result<(), String> {
    if fixture(state)?
        .exists(&name)
        .map_err(|error| error.to_string())?
    {
        return Err(format!("{name} exists, but resolution must not create it"));
    }
    Ok(())
}

#[scenario(
    path = "tests/features/workspace_selection.feature",
    name = "Virtual workspace defaults follow default-members"
)]
fn virtual_workspace_defaults_follow_default_members(state: SelectionState) {
    let _ = state;
}

#[scenario(
    path = "tests/features/workspace_selection.feature",
    name = "An explicit member manifest anchors the default selection"
)]
fn an_explicit_member_manifest_anchors_the_default_selection(state: SelectionState) {
    let _ = state;
}

#[scenario(
    path = "tests/features/workspace_selection.feature",
    name = "Excluded members never appear in a workspace selection"
)]
fn excluded_members_never_appear_in_a_workspace_selection(state: SelectionState) {
    let _ = state;
}

#[scenario(
    path = "tests/features/workspace_selection.feature",
    name = "A name shared with a non-member selects only the member"
)]
fn a_name_shared_with_a_non_member_selects_only_the_member(state: SelectionState) {
    let _ = state;
}

#[scenario(
    path = "tests/features/workspace_selection.feature",
    name = "Hyphen and underscore names are distinct"
)]
fn hyphen_and_underscore_names_are_distinct(state: SelectionState) {
    let _ = state;
}

#[scenario(
    path = "tests/features/workspace_selection.feature",
    name = "Unknown packages enumerate the valid identifiers"
)]
fn unknown_packages_enumerate_the_valid_identifiers(state: SelectionState) {
    let _ = state;
}

#[scenario(
    path = "tests/features/workspace_selection.feature",
    name = "A single-target command rejects several default members"
)]
fn a_single_target_command_rejects_several_default_members(state: SelectionState) {
    let _ = state;
}

#[scenario(
    path = "tests/features/workspace_selection.feature",
    name = "Resolution leaves the project unchanged"
)]
fn resolution_leaves_the_project_unchanged(state: SelectionState) {
    let _ = state;
}
