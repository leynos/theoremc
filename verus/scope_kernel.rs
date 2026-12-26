//! Mirror of crates/theoremc-core/src/harness_plan/kernel.rs, proved with Verus.
//!
//! The abstract model (design §8.6, ADR-0006 decision 6): a plan is a finite
//! ordered sequence E of scope events. Event `i` optionally defines one binding
//! ordinal, uses an ordered sequence of binding ordinals, and introduces one
//! identity ordinal. Ordinals are interning artefacts of one validation run, so
//! nothing below depends on their numeric value, only on equality
//! (`REQ-verified-scope`).
//!
//! The scan reports the least event index whose admissibility fails, applying a
//! fixed local precedence: an undefined use (at its first ordered use position),
//! then a duplicate definition, then a duplicate identity. Every use is judged
//! against the *strict prefix*, so an event never sees its own definition.
//!
//! Proved obligations:
//!
//! - `L-prefix` (`lemma_prefix_extension`): appending one event extends a
//!   well-formed prefix exactly when it is admissible against that prefix.
//! - `L-sound` / `L-complete` (`lemma_scan_iff_wf`): the abstract scan reports
//!   nothing exactly for well-formed sequences.
//! - `L-first` (`lemma_scan_first`): a reported violation is the least one from
//!   the scan's start, its reported kind is exactly the local rule with the
//!   first undefined-use position, and the executable result equals
//!   `scan(events@)`.
//! - `L-renaming` (`lemma_renaming_preserves_scan`): independent injective
//!   renamings of the binding and identity domains preserve the scan result.
//! - Representable indices (`lemma_index_roundtrip`): the `int`/`usize`
//!   identity cast round-trips under a `usize::MAX` length premise.
//!
//! The executable bodies live in `scope_kernel/exec.rs` and carry
//! `MIRROR-BEGIN`/`MIRROR-END` markers. `crates/theoremc-runner/tests/verus_mirror.rs`
//! requires every marked executable line to equal the marked body in
//! `crates/theoremc-core/src/harness_plan/kernel.rs`; mirror-only lines must
//! carry a `// ghost` marker and be verified proof-only by the checker. The
//! checker compares marked bodies only, not signatures, data definitions,
//! callers, or the operation-to-event adapter.
//!
//! The executable claim is scoped to representable indices and successful
//! allocations; resource exhaustion lies outside the semantic theorem. No
//! `assume`, `admit`, or external body appears below. The pinned Verus/Z3 pair
//! is the trusted toolchain for the proved fragment.

use vstd::prelude::*;

verus! {

broadcast use vstd::seq::group_seq_axioms;

mod model;
mod exec;
mod proofs_core;
mod proofs_scan;
mod proofs_support;
mod proofs_rename;
mod proofs_renaming;
mod proofs_scan_renaming;

} // verus!

/// Empty entry point so the Verus crate has a conventional binary root.
fn main() {}
