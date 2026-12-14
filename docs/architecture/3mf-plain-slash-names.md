# Plain `--export-3mf`: slash in object names

## Boundary and upstream behavior

The split-model writer names each part file
`3D/Objects/<object name>_<backup id>.model`
(`bbs_3mf.cpp:7360`) with no sanitization: an object named `a/b`
exports a nested split member `3D/Objects/a/b_1.model` and a root
component pointing at it (measured in both lanes, premise census).

Rust destination: the name check in
`crates/ares-core/src/project/export/geometry/load.rs` (the writer
itself already formats the name into the member path verbatim).

## Current Ares gap

`geometry::plain` refuses any loaded object name containing `/` or
`\\`, although the export path construction handles both verbatim.

## Contract

Object names containing `/` or `\\` are admitted and used verbatim
in split member paths; a NUL byte in a name stays refused.

## Included and deferred behavior

Included: a single mesh object named `a/b`. Deferred: none beyond
this guard term.

## Verification

Public-API parity case over the generated input, both binaries,
plain `--export-3mf` argv, both lanes, strict member compare.
