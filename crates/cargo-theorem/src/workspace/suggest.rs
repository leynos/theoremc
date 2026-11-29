//! Deterministic suggestions for unmatched package specifications.
//!
//! Ranking is stable and cheap enough to run for every diagnostic: candidates
//! that equal the specification after normalizing case and `-`/`_` come
//! first, then candidates within edit distance two, ordered by distance and
//! name. The list is bounded by [`MAX_SUGGESTIONS`](super::MAX_SUGGESTIONS).

use super::MAX_SUGGESTIONS;
use super::model::PackageName;

/// Return at most [`MAX_SUGGESTIONS`](super::MAX_SUGGESTIONS) ranked names.
pub(crate) fn suggestions(spec: &str, names: &[PackageName]) -> Vec<String> {
    let normalized_spec = normalize(spec);
    let mut ranked = names
        .iter()
        .filter_map(|name| rank(&normalized_spec, name))
        .collect::<Vec<_>>();
    // Keep only the best tier: a normalized-equality hit when there is one,
    // otherwise the shortest edit distance. Offering every name within two
    // edits turned `fop` into a suggestion for both `foo` and `app`, which is
    // noise rather than guidance.
    if let Some(best) = ranked.iter().min_by_key(|entry| (entry.0, entry.1)) {
        let best_rank = (best.0, best.1);
        ranked.retain(|entry| (entry.0, entry.1) == best_rank);
    }
    ranked.sort_by(|left, right| left.2.cmp(right.2));
    ranked
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(_, _, name)| name.to_string())
        .collect()
}

/// Rank one candidate, or reject it when it is not close enough.
fn rank<'a>(normalized_spec: &str, name: &'a PackageName) -> Option<(u8, usize, &'a PackageName)> {
    let normalized_name = normalize(name.as_str());
    if normalized_name == normalized_spec {
        return Some((0, 0, name));
    }
    let distance = edit_distance(normalized_spec, &normalized_name);
    (distance <= 2).then_some((1, distance, name))
}

/// Fold case and treat `-` and `_` as the same separator.
fn normalize(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '-' => '_',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

/// Compute the Levenshtein edit distance between two strings.
///
/// The implementation keeps two rows and never indexes a slice, which keeps
/// it compatible with the workspace's `indexing_slicing` policy.
fn edit_distance(left: &str, right: &str) -> usize {
    let right_chars = right.chars().collect::<Vec<_>>();
    let mut previous = (0..=right_chars.len()).collect::<Vec<_>>();
    for (row, left_char) in left.chars().enumerate() {
        let mut current = Vec::with_capacity(previous.len());
        current.push(row + 1);
        for (column, right_char) in right_chars.iter().enumerate() {
            let substitution = previous
                .get(column)
                .copied()
                .unwrap_or_default()
                .saturating_add(usize::from(left_char != *right_char));
            let deletion = previous
                .get(column + 1)
                .copied()
                .unwrap_or_default()
                .saturating_add(1);
            let insertion = current
                .get(column)
                .copied()
                .unwrap_or_default()
                .saturating_add(1);
            current.push(substitution.min(deletion).min(insertion));
        }
        previous = current;
    }
    previous.last().copied().unwrap_or_default()
}

#[cfg(test)]
#[path = "suggest_property_tests.rs"]
mod property_tests;
