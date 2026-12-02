# OrthoConfig v0.12.0 documentation provenance

The current OrthoConfig guides in this repository are immutable copies of the
`v0.12.0` release documentation. They were imported from the pinned commit
below. The v0.10.0 and v0.9.0 migration guides remain available as history.

## Source

- Repository: <https://github.com/leynos/ortho-config>
- Tag: `v0.12.0`
- Tag object: `33317381aeab22b4639aa1733658b1c23e2baa2a`
- Peeled commit: `00d273c3bf3fa0b8009195c67be354df907c4a41`
- Tag verification: the fetched tag object and peeled commit matched the values
  supplied by issue #306.
- Published release: `ortho_config` 0.12.0 and `cargo-orthohelp` 0.12.0 were
  published to crates.io on 2026-12-01 with a declared Rust 1.89.0 floor.

## Imported files

| Upstream path                     | Local path                                     | SHA-256                                                            |
| --------------------------------- | ---------------------------------------------- | ------------------------------------------------------------------ |
| `docs/users-guide.md`             | `docs/ortho-config/users-guide.md`             | `cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf` |
| `docs/v0-12-0-migration-guide.md` | `docs/ortho-config/v0-12-0-migration-guide.md` | `1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1` |

Each local file was written from
`git show 00d273c3bf3fa0b8009195c67be354df907c4a41:<upstream-path>` without
text conversion. Repository formatting must preserve these exact bytes.

The v0.12.0 package manifests at the same commit declare Rust 1.89.0 and keep
the default `serde_json` and TOML features. This was checked against the
immutable upstream manifests; it does not replace the imported release guides
as the integration reference.

## Retained historical guides

`docs/ortho-config/v0-10-0-migration-guide.md` remains the imported v0.10.0
document recorded in
[v0.10.0 documentation provenance](ortho-config-v0-10-0-provenance.md).
`docs/ortho-config/v0-9-0-migration-guide.md` remains a redirect to the
upstream v0.9.0 guide. `docs/ortho-config/users-guide.md` tracks the current
release, so the v0.10.0 users' guide bytes are recorded in the historical
provenance record rather than retained as a second live copy.

## Preserved relative links

The imported Markdown retains its upstream relative links and exact bytes. Both
guides are co-located under their upstream filenames, so links between them
resolve locally. Small local redirect pages keep all other relative targets
resolvable without editing either imported guide. These pages are not imported
source; each points to the corresponding path at the immutable commit above.

| Local redirect target                                                                    | Pinned upstream target                             |
| ---------------------------------------------------------------------------------------- | -------------------------------------------------- |
| `docs/examples/hello_world/README.md`                                                    | [Hello World example][upstream-example]            |
| `docs/ortho-config/adrs/adr-0004-cargo-external-subcommand-entry-point.md`               | [ADR-0004][upstream-adr-0004]                      |
| `docs/ortho-config/adrs/adr-0029-windows-path-shapes-in-injected-working-directories.md` | [ADR-0029][upstream-adr-0029]                      |
| `docs/ortho-config/cargo-orthohelp-api-guide.md`                                         | [cargo-orthohelp API guide][upstream-help-api]     |
| `docs/ortho-config/cargo-orthohelp-design.md`                                            | [cargo-orthohelp design][upstream-help-design]     |
| `docs/ortho-config/developers-guide.md`                                                  | [upstream developer's guide][upstream-dev-guide]   |
| `docs/ortho-config/v0-11-0-migration-guide.md`                                           | [v0.11.0 migration guide][upstream-v011-migration] |
| `docs/ortho-config/v0-9-0-migration-guide.md`                                            | [v0.9.0 migration guide][upstream-v09-migration]   |
| `docs/ortho_l10n/README.md`                                                              | [ortho_l10n README][upstream-l10n-readme]          |
| `docs/README.md`                                                                         | [README section][upstream-readme-install]          |
| `docs/CHANGELOG.md`                                                                      | [upstream changelog][upstream-changelog]           |

Four imported links carry fragments:
`developers-guide.md#development-build-standard`,
`developers-guide.md#the-manual-requirement-schema-contract`,
`cargo-orthohelp-api-guide.md#structured-output-rule`, and
`v0-11-0-migration-guide.md#6-collect-bridge-cache-metrics-from-the-cli`. The
local redirect pages link to the anchored upstream sections.

[upstream-adr-0004]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/adrs/adr-0004-cargo-external-subcommand-entry-point.md
[upstream-adr-0029]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/adrs/adr-0029-windows-path-shapes-in-injected-working-directories.md
[upstream-changelog]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/CHANGELOG.md
[upstream-dev-guide]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/developers-guide.md
[upstream-example]: https://github.com/leynos/ortho-config/tree/00d273c3bf3fa0b8009195c67be354df907c4a41/examples/hello_world
[upstream-help-api]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/cargo-orthohelp-api-guide.md
[upstream-help-design]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/cargo-orthohelp-design.md
[upstream-l10n-readme]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/ortho_l10n/README.md
[upstream-readme-install]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/README.md#install-the-documentation-generator
[upstream-v011-migration]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/v0-11-0-migration-guide.md
[upstream-v09-migration]: https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/v0-9-0-migration-guide.md
