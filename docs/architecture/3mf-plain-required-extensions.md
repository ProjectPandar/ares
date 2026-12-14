# Plain `--export-3mf`: required extensions attribute

## Boundary and upstream behavior

The upstream importer parses the root `requiredextensions` attribute
without gating the load on it; the exporter always writes its own
production-extension declaration (`requiredextensions="p"`). Ares'
shared model parse likewise records the attribute without using it
downstream (the loaded graph ignores it).

Rust destination: the advanced-admission guard in
`crates/ares-core/src/project/export/geometry/load.rs`.

## Current Ares gap

`geometry::plain` refuses any non-empty root `requiredextensions`,
although admission, geometry, and export are otherwise unaffected.

## Contract

A non-empty `requiredextensions` attribute is admitted on the plain
route; exported archives keep the writer's own declaration.

## Included and deferred behavior

Included: a single mesh object whose model carries
`requiredextensions="m"`. Deferred: extension-specific content that
depends on the declaration (material/color-group content is covered
by its own slices).

## Verification

Public-API parity case over the generated input, both binaries,
plain `--export-3mf` argv, both lanes, strict member compare.
