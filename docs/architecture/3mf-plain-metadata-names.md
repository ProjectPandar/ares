# Plain `--export-3mf`: arbitrary root metadata names

## Boundary and upstream behavior

The upstream importer stores every root `<metadata>` entry in
`metadata_items` (`bbs_3mf.cpp:4167-4188` handles the bbl-family tags
among them; `:4255-4258` seeds the writer map with all entries), and
the exporter writes them back at their sorted positions beside the
regenerated tags (measured: an `OtherVendor` entry round-trips in
both lanes). Ares' plain route already collects the full metadata
map for the writer (`xml/metadata.rs` merges loaded entries into
its sorted output); only the admission name list refuses.

Rust destination: the advanced-admission guard in
`crates/ares-core/src/project/export/geometry/load.rs`.

## Current Ares gap

`geometry::plain` refuses root metadata names outside
`Application`/`OrcaSlicer`/`slic3rpe:Version3mf`, although the
writer path for arbitrary names already exists and matches Native
for the admitted version-tag name.

## Contract

Any root metadata name is admitted on the plain route; entries are
carried to the writer's loaded-metadata map exactly as today
(last entry wins per name), and bbl-family detection is unchanged.

## Included and deferred behavior

Included: an `OtherVendor` root entry over a single mesh object.
Deferred: object-level metadata handling (plain objects carry no
metadata elements in this route's loader domain either).

## Verification

Public-API parity case over the generated input, both binaries,
plain `--export-3mf` argv, both lanes, strict member compare.
