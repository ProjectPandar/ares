# Negative slice selections on saved projects

## Upstream behaviour

OrcaSlicer v2.5.0 reads `--slice` as a signed integer. For a saved
project it validates the signed selector against the plate count before
slicing (`src/OrcaSlicer.cpp:5291-5299`, message at `:5293`): a selector
below zero or above the plate count logs `invalid plate id <n>, total
<count>`, records the invalid-parameters exit reason (-2) in
`result.json`, prints the found-error line, and exits 254. No G-code is
written. Selectors 0 (all plates) and 1..=count slice normally.

## Ares boundary and scope

`crates/ares-cli/src/direct_project.rs` converts the signed selector to
`u32` before the project is opened, so a negative selector fails with a
CLI-local message and exit 1, never reaching the core plate validation
that already handles selectors above the plate count
(`SliceError::MissingProjectPlate`, mapped to the same -2 family in
`crates/ares-cli/src/failure/mapping.rs`).

Included: route negative saved-project selections through that existing
core validation (signed range check where the plate count is known,
convert to unsigned only after it passes), so `--slice -1` matches the
upstream invalid-plate record, stdout line, and exit 254.

Deferred: direct-STL negative selectors (already covered by
`direct-stl-negative-slice-selector.md`), repeated `--slice` flags, and
the no-selector GUI fallback.

## Parity checks

A saved two-plate project sliced with `--slice -1` finishes with exit
254 and only `result.json` in the output directory, in both comparison
lanes. Selectors 0, 1, 2 and an above-count selector keep their current
outcomes.
