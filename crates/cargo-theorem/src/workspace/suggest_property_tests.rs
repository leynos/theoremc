//! Property tests for the suggestion ranking and edit distance.
//!
//! The properties pin the bounded, deterministic contract: at most
//! `MAX_SUGGESTIONS` known names, the normalized-equality tier first,
//! otherwise the minimum edit-distance tier within two edits, sorted by name
//! and independent of input order.

use proptest::prelude::*;

use crate::workspace::MAX_SUGGESTIONS;
use crate::workspace::identity::PackageName;

use super::{edit_distance, normalize, suggestions};

/// A generated package-name candidate.
fn name_strategy() -> impl Strategy<Value = PackageName> {
    "[a-z][a-z0-9_-]{0,7}".prop_map(PackageName::new)
}

/// A reference Levenshtein distance over character vectors.
fn reference(left_text: &str, right_text: &str) -> usize {
    let left = left_text.chars().collect::<Vec<_>>();
    let right = right_text.chars().collect::<Vec<_>>();
    let mut previous = (0..=right.len()).collect::<Vec<_>>();
    for (row, left_char) in left.iter().enumerate() {
        let mut current = Vec::with_capacity(previous.len());
        current.push(row + 1);
        for (column, right_char) in right.iter().enumerate() {
            let substitution = previous.get(column).copied().unwrap_or_default()
                + usize::from(left_char != right_char);
            let deletion = previous.get(column + 1).copied().unwrap_or_default() + 1;
            let insertion = current.get(column).copied().unwrap_or_default() + 1;
            current.push(substitution.min(deletion).min(insertion));
        }
        previous = current;
    }
    previous.last().copied().unwrap_or_default()
}

proptest! {
    #[test]
    fn suggestions_are_bounded_and_known(
        spec in "[a-z][a-z0-9_-]{0,7}",
        names in proptest::collection::vec(name_strategy(), 0..12),
    ) {
        let result = suggestions(&spec, &names);
        prop_assert!(
            result.len() <= MAX_SUGGESTIONS,
            "{} suggestions exceed the bound",
            result.len()
        );
        for suggestion in &result {
            prop_assert!(
                names.iter().any(|name| name.as_str() == suggestion),
                "{suggestion} is not one of the input names"
            );
        }
    }

    #[test]
    fn normalized_equal_names_are_the_only_tier(
        base in "[a-z]{2,5}",
        separator in prop_oneof![Just('-'), Just('_')],
        tail in "[a-z]{1,5}",
        names in proptest::collection::vec(name_strategy(), 0..8),
    ) {
        let variant = format!("{base}{separator}{tail}");
        let spec = if separator == '-' {
            variant.replace('-', "_")
        } else {
            variant.replace('_', "-")
        };
        let mut candidates = names;
        candidates.push(PackageName::new(&variant));

        let result = suggestions(&spec, &candidates);

        prop_assert!(!result.is_empty());
        for suggestion in &result {
            prop_assert_eq!(
                normalize(suggestion),
                normalize(&spec),
                "a normalized-equal candidate must be the only tier"
            );
        }
    }

    #[test]
    fn otherwise_the_minimum_distance_tier_is_returned(
        spec in "[a-z]{1,6}",
        names in proptest::collection::vec(name_strategy(), 0..10),
    ) {
        let normalized_spec = normalize(&spec);
        let has_equal = names
            .iter()
            .any(|name| normalize(name.as_str()) == normalized_spec);
        prop_assume!(!has_equal);

        let result = suggestions(&spec, &names);
        let minimum = names
            .iter()
            .map(|name| edit_distance(&normalized_spec, &normalize(name.as_str())))
            .min();

        match minimum {
            Some(distance) if distance <= 2 => {
                prop_assert!(!result.is_empty());
                for suggestion in &result {
                    prop_assert_eq!(
                        edit_distance(&normalized_spec, &normalize(suggestion)),
                        distance,
                        "every suggestion must share the minimum distance"
                    );
                }
            }
            _ => prop_assert!(result.is_empty()),
        }
    }

    #[test]
    fn output_is_sorted_and_independent_of_input_order(
        spec in "[a-z][a-z0-9_-]{0,7}",
        names in proptest::collection::vec(name_strategy(), 0..12),
    ) {
        let result = suggestions(&spec, &names);
        let mut sorted = result.clone();
        sorted.sort();
        prop_assert_eq!(&result, &sorted, "suggestions must be name-sorted");

        let mut reversed = names;
        reversed.reverse();
        prop_assert_eq!(
            result,
            suggestions(&spec, &reversed),
            "suggestions must not depend on input order"
        );
    }

    #[test]
    fn edit_distance_is_symmetric_and_zero_only_for_equal(
        left in "[a-z]{0,6}",
        right in "[a-z]{0,6}",
    ) {
        prop_assert_eq!(edit_distance(&left, &right), edit_distance(&right, &left));
        prop_assert_eq!(edit_distance(&left, &right) == 0, left == right);
    }

    #[test]
    fn edit_distance_matches_the_reference(left in "[a-z]{0,4}", right in "[a-z]{0,4}") {
        prop_assert_eq!(edit_distance(&left, &right), reference(&left, &right));
    }
}
