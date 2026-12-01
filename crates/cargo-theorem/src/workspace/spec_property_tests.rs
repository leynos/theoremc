//! Property tests for the specification grammar and exact matching.
//!
//! The properties are the plan's `L-roundtrip`, `L-partial`, and `INV-exact`
//! obligations. Names and versions are generated within Cargo's grammar so
//! that a failing case is a real specification, not a parser artefact.

use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;
use semver::{BuildMetadata, Prerelease, Version};

use crate::workspace::model::{PackageId, PackageName, WorkspaceMember};
use crate::workspace::spec::{PackageSpec, PartialVersion};

/// A package name within Cargo's grammar.
fn name_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z][a-z0-9_-]{0,15}",
        ("[a-z]{2,4}", Just('\u{0301}')).prop_map(|(base, mark)| format!("{base}{mark}")),
    ]
}

/// A name that always contains exactly one separator.
fn separated_name_strategy() -> impl Strategy<Value = String> {
    (
        "[a-z]{1,4}",
        prop_oneof![Just('-'), Just('_')],
        "[a-z]{1,4}",
    )
        .prop_map(|(left, separator, right)| format!("{left}{separator}{right}"))
}

/// An optional pre-release within the grammar.
fn prerelease_strategy() -> impl Strategy<Value = Option<String>> {
    proptest::option::of("[a-z]{1,5}")
}

/// An optional build metadata value within the grammar.
fn build_strategy() -> impl Strategy<Value = Option<String>> {
    proptest::option::of("[a-z]{1,5}(\\.[0-9]{1,3})?")
}

/// Build a version from its parts.
fn version(
    components: (u64, u64, u64),
    pre: Option<&str>,
    build: Option<&str>,
) -> Result<Version, semver::Error> {
    let (major, minor, patch) = components;
    Ok(Version {
        major,
        minor,
        patch,
        pre: match pre {
            Some(text) => Prerelease::new(text)?,
            None => Prerelease::EMPTY,
        },
        build: match build {
            Some(text) => BuildMetadata::new(text)?,
            None => BuildMetadata::EMPTY,
        },
    })
}

/// Build a member for one name, version, and opaque identifier.
fn member(name: &str, version: &Version, id: &str) -> WorkspaceMember {
    WorkspaceMember::new(
        PackageName::new(name),
        version.clone(),
        PackageId::new(id),
        camino::Utf8PathBuf::from(format!("{name}/Cargo.toml")),
    )
}

proptest! {
    #[test]
    fn every_member_round_trips_every_specification_form(
        name in name_strategy(),
        major in 0u64..10_000,
        minor in 0u64..10_000,
        patch in 0u64..10_000,
        pre in prerelease_strategy(),
        build in build_strategy(),
    ) {
        let version = version((major, minor, patch), pre.as_deref(), build.as_deref())
            .expect("the generated version is valid");
        let id = format!("path+file:///ws/{name}#{version}");
        let member = member(&name, &version, &id);
        let texts = [
            name.clone(),
            format!("{name}@{version}"),
            format!("{name}:{version}"),
            id,
        ];
        for text in texts {
            let spec = PackageSpec::parse(&text)
                .expect("a generated member spec must parse");
            prop_assert!(
                spec.matches(&member),
                "{} did not match its own member",
                text
            );
        }
    }

    #[test]
    fn every_version_prefix_matches_and_a_changed_component_does_not(
        major in 0u64..10_000,
        minor in 0u64..10_000,
        patch in 0u64..10_000,
        pre in prerelease_strategy(),
        build in build_strategy(),
    ) {
        let version = version((major, minor, patch), pre.as_deref(), build.as_deref())
            .expect("the generated version is valid");
        let mut prefixes = Vec::new();
        if version.pre.is_empty() {
            prefixes.push(format!("{major}"));
            prefixes.push(format!("{major}.{minor}"));
        }
        prefixes.push(version.to_string());
        for prefix in prefixes {
            let partial = PartialVersion::parse(&prefix)
                .expect("a version prefix must parse");
            prop_assert!(
                partial.matches(&version),
                "{} did not match {}",
                prefix,
                version
            );
        }
        let changed = PartialVersion::parse(&format!("{}", major + 1))
            .expect("the changed version must parse");
        prop_assert!(!changed.matches(&version));
    }

    #[test]
    fn near_miss_names_and_versions_do_not_match(
        name in name_strategy(),
        major in 0u64..10_000,
        minor in 0u64..10_000,
        patch in 0u64..10_000,
        build in build_strategy(),
    ) {
        let version = version((major, minor, patch), None, build.as_deref())
            .expect("the generated version is valid");
        let member = member(&name, &version, &format!("path+file:///ws/{name}"));

        let flipped = flip_case(&name);
        if flipped != name {
            let spec = PackageSpec::parse(&flipped).expect("the flipped name parses");
            prop_assert!(!spec.matches(&member), "{} matched {}", flipped, name);
        }

        let swapped = swap_separators(&name);
        if swapped != name {
            let spec = PackageSpec::parse(&swapped).expect("the swapped name parses");
            prop_assert!(!spec.matches(&member), "{} matched {}", swapped, name);
        }

        if name.chars().count() > 1 {
            let dropped = name.chars().take(name.chars().count() - 1).collect::<String>();
            prop_assert_ne!(&dropped, &name);
            let spec = PackageSpec::parse(&dropped).expect("the dropped name parses");
            prop_assert!(!spec.matches(&member), "{} matched {}", dropped, name);
        }

        let bumped = version.clone();
        let spec = PackageSpec::parse(&format!("{name}@{}.{}", bumped.major, bumped.minor + 1))
            .expect("the bumped version parses");
        prop_assert!(!spec.matches(&member));

        if let Some(build_text) = build {
            let other = format!("{build_text}-other");
            let build_spec = PackageSpec::parse(&format!(
                "{name}@{}.{}.{}+{other}",
                version.major, version.minor, version.patch
            ))
            .expect("the perturbed build metadata parses");
            prop_assert!(!build_spec.matches(&member));
        }
    }
}

/// Flip the case of the first alphabetic character.
fn flip_case(name: &str) -> String {
    name.char_indices()
        .find(|(_, character)| character.is_ascii_alphabetic())
        .map_or_else(
            || name.to_owned(),
            |(index, character)| {
                let mut flipped = name.to_owned();
                flipped.replace_range(
                    index..index + character.len_utf8(),
                    &character.to_ascii_uppercase().to_string(),
                );
                flipped
            },
        )
}

/// Swap `-` and `_`, leaving other names unchanged.
fn swap_separators(name: &str) -> String {
    name.chars()
        .map(|character| match character {
            '-' => '_',
            '_' => '-',
            other => other,
        })
        .collect()
}

#[test]
fn generated_names_cover_both_separators_and_prereleases() {
    let mut runner = TestRunner::default();
    let strategy = (
        separated_name_strategy(),
        prerelease_strategy(),
        build_strategy(),
    );
    let mut saw_hyphen = false;
    let mut saw_underscore = false;
    let mut saw_prerelease = false;
    let mut saw_release = false;
    let mut saw_build = false;
    let mut saw_plain_version = false;
    for _ in 0..128 {
        let (name, pre, build) = strategy
            .new_tree(&mut runner)
            .expect("the generator must produce a case")
            .current();
        saw_hyphen |= name.contains('-');
        saw_underscore |= name.contains('_');
        saw_prerelease |= pre.is_some();
        saw_release |= pre.is_none();
        saw_build |= build.is_some();
        saw_plain_version |= build.is_none();
    }

    assert!(saw_hyphen, "the generator must reach hyphenated names");
    assert!(saw_underscore, "the generator must reach underscored names");
    assert!(saw_prerelease, "the generator must reach pre-releases");
    assert!(saw_release, "the generator must reach plain releases");
    assert!(saw_build, "the generator must reach build metadata");
    assert!(
        saw_plain_version,
        "the generator must reach versions without build metadata"
    );
}

#[test]
fn both_cargo_identifier_shapes_match_a_member_with_that_identifier() {
    let name = "foo-bar";
    let version = Version::new(1, 4, 3);
    let shapes = [
        format!("path+file:///ws/{name}#{version}"),
        format!("path+file:///ws#{name}@{version}"),
    ];
    for id in shapes {
        let member = member(name, &version, &id);
        let spec = PackageSpec::parse(&id).expect("the identifier must parse");
        assert!(
            spec.matches(&member),
            "{id} must match a member with that identifier"
        );
    }
}
