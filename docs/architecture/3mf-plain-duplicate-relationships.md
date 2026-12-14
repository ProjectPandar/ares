# Plain `--export-3mf`: duplicate and extra root relationships

## Boundary and upstream behavior

`_handle_start_relationship` (`bbs_3mf.cpp:5155-5162`): the first
relationship whose type ends in `3dmodel` under the Microsoft
3D-manufacturing namespace sets the start part path; every later one
is collected as a sub-model path. Measured on the pinned Native
binary: a second model relationship pointing at a missing part is
ignored for root selection (first wins, rc 0), while a missing first
target fails the load (rc 250). Other relationship types (thumbnails
and the like) are recorded independently at `:5163-5170`.

Rust destination: `resolve_required` in
`crates/ares-core/src/project/relationships.rs` (first match wins,
as upstream) and the root-relationship admission in
`crates/ares-core/src/project/export/geometry/load.rs`.

## Current Ares gap

`resolve_required` errors when the required type repeats, and the
plain guard additionally requires exactly one relationship in total,
although upstream selects the first model relationship and ignores
the rest for root purposes.

## Contract

1. Root model resolution takes the first matching relationship;
   later duplicates and other-type relationships do not affect it.
2. The plain route no longer requires exactly one root relationship;
   it requires the resolved model path to be the root model part, as
   before.

## Included and deferred behavior

Included: a duplicate model relationship whose second target is
missing (first wins), over a single mesh object. Deferred: later
model relationships as genuine sub-model parts (external component
targets, separate slice) — they are not enqueued from the root
relationships part here.

## Verification

Public-API parity case over the generated input, both binaries,
plain `--export-3mf` argv, both lanes, strict member compare.
