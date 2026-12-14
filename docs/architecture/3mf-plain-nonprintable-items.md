# Plain `--export-3mf`: non-printable build items

## Boundary and upstream behavior

A build item's `printable` attribute creates a non-printable instance
(`_create_object_instance`, `bbs_3mf.cpp:4361`; the attribute is read
at `:4132`). The CLI arrange separates non-printable instances, nests
them on virtual beds, and moves them to the last virtual bed
(`OrcaSlicer.cpp:6012`, `:6078-6089`); the arrange port in Ares
already mirrors that grouping (`plater/arrange_job/finalize.rs`).
The exporter writes the flag back on the build item
(`bbs_3mf.cpp:7422-7428`).

Rust destination: the advanced-admission guard and the per-instance
printable flag in `crates/ares-core/src/project/export/geometry/load.rs`
(the conversion currently writes `printable=true` unconditionally).

## Current Ares gap

`geometry::plain` refuses non-printable items, and its conversion
would drop the flag even if admitted.

## Contract

Non-printable items are admitted; each exported instance carries the
loaded instance's printable flag. Placement follows the existing
arrange outcome for the unprintable group.

## Included and deferred behavior

Included: a single non-printable mesh item on the default arranged
route. Deferred: mixed printable/non-printable multi-object inputs
(arrange grouping interaction beyond the single witness).

## Verification

Public-API parity case over the generated input, both binaries,
plain `--export-3mf` argv, both lanes, strict member compare.
