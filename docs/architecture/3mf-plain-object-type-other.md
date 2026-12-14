# Plain `--export-3mf`: object type `other`

## Boundary and upstream behavior

The upstream importer records the object `type` attribute on the
current object; for the plain route an object typed `other` is built
and exported as an ordinary model part like any mesh object (measured
at census: Native exports it as a normal split object, `normal_part`
in model settings, both lanes). Ares' loader likewise builds the
object without consulting the type; only the plain admission guard
distinguishes it (`ModelObjectType::Other` in
`project/model_xml.rs`).

Rust destination: the advanced-admission guard in
`crates/ares-core/src/project/export/geometry/load.rs`.

## Current Ares gap

`geometry::plain` refuses any routed object whose parsed type is not
`Model`, although geometry, settings sourcing, and placement for such
an object are identical to a model object downstream.

## Contract

Objects typed `other` are admitted on the plain route and exported
exactly as model objects. Other type spellings are unchanged (the
shared model parse rejects values outside `model`/`other` before
admission, upstream included).

## Included and deferred behavior

Included: single mesh object with `type="other"`. Deferred: the
remaining 3MF object type spellings (`support`, `solid-support`,
`surface`) — parse-level handling, separate slice if witnessed.

## Verification

Public-API parity case over the generated `type="other"` input: both
binaries, plain `--export-3mf` argv, both lanes, strict member compare.
