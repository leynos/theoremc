# Verus pins

`make verus` proves the command runner's kernels and the harness plan's flat
scope kernel with the Verus release pinned here. The proofs live in
[`verus/`](../../verus); this directory holds only the release pins and their
download digest.

## Pins

- `VERSION` names one Verus release tag, for example
  `0.2026.11.29.f823b28`.
- `SHA256SUMS` records the digest of every published archive for that release
  in `sha256sum` format. The installer looks up the row whose file name matches
  the archive it is about to download; a missing row is a hard failure, and a
  digest mismatch removes the pending file.

Verus publishes archives without a checksum file, so a pin update downloads the
archive for the chosen release and records its digest:

```bash
version=0.2026.11.29.f823b28
curl -fsSLO "https://github.com/verus-lang/verus/releases/download/release/${version}/verus-${version}-x86-linux.zip"
sha256sum "verus-${version}-x86-linux.zip" >> SHA256SUMS
printf '%s\n' "${version}" > VERSION
rm "verus-${version}-x86-linux.zip"
```

Keep every target's row so a different host can verify the same release, and
keep the rows sorted by file name.

## Commands

`make install-verus` installs the pinned release under `.verus/<version>/`,
which Git ignores. `make verus` runs the proof root `verus/runner_contract.rs`.
Both delegate through `$(PROVER_TOOLS)`, an `override` locked to the revision in
`tools/rust-prover-tools/REF`, so an inherited `PROVER_TOOLS` value cannot
replace the installer or its digests.

`make verus` is deliberately absent from `make all`, `make test`, and
`make lint`: the proofs need a prover download, while the ordinary test gate
runs the mirror tripwire that keeps the proved copies equal to production.

CI runs the same commands through the shared `install-prover-tools` action in
`.github/workflows/verus.yml`. The required `build-test` lane in
`.github/workflows/ci.yml` also detects changes to the covered proof paths and
runs the pinned `make install-verus` and `make verus` targets, so proof changes
cannot merge without a proof under the repository's `main-required-checks`
ruleset.

## Mirror rule

Each production kernel body sits between `// MIRROR-BEGIN <name>` and
`// MIRROR-END <name>` in `crates/theoremc-runner/src` or
`crates/theoremc-core/src/harness_plan`, and the Verus `exec fn` body sits
between the same markers in `verus/`. Proof-only lines in the mirror carry a
trailing `// ghost` tag. The tripwire in
`crates/theoremc-runner/tests/verus_mirror.rs` and its `tests/mirror_support`
normalizer validate that each tagged line is proof-only (empty, loop
invariant/decreases clause, proof block, ghost assertion, or ghost binding),
reject executable lines hidden behind the tag, reject executable text after a
closed proof block or complete ghost statement, drop comments and validated
tags, collapse whitespace, and require the two bodies to be equal. The checker
covers marked executable text only; it does not check signatures, data
definitions, callers, or adapter semantics.

A change to a proved kernel therefore needs the same textual change in its
mirror. Verus files contain no `assume`, `admit`, or
`#[verifier::external_body]`. The acceptance sequence runs the separate check
`rg -n '\b(assume|admit)\s*\(|external_body' verus/` after `make verus`; the
Makefile target itself performs no search.
