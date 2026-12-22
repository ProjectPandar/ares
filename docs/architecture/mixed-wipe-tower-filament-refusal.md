# Mixed wipe-tower filament refusal

## Source boundary

At OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Print.cpp:2441-2451` rejects a project whose
`wipe_tower_filament` selects a mixed (virtual) slot before the tower is
planned. The guard is inside the wipe-tower/belt-purge block and only applies
when `has_wipe_tower()` is true (`Print.cpp:5189-5207`) and the positive
one-based selector resolves to a true `filament_is_mixed` entry. The returned
diagnostic is `"The wipe tower filament cannot be a mixed filament."`; it has no
option key and therefore reaches `OrcaSlicer.cpp` as a generic `-51` validation
failure.

The Ares destination is
`crates/ares-core/src/print/validate/mixed_tower_filament.rs`, called from
`print/validate.rs::validate_applied_project` after the golden-range and
clearance checks and before `estimated_tower::validate`. It reads
`resolved.views.full` and the resolved raw project settings. The existing
`project::effective_config::usage::has_wipe_tower` predicate supplies the tower
eligibility condition, and `SliceError::Validate` supplies the `-51` family.

## Included behavior

- Apply only when print objects exist, `has_wipe_tower` is true, the selector is
  positive, and its zero-based slot is within the `filament_is_mixed` vector.
- Read the mixed flags from the applied raw project settings using the same
  scalar/list token semantics as the other validation readers (`1` and `true`
  are enabled).
- Return `SliceError::Validate` with `PrintValidationKind::Generic`, the exact
  message above, and the ordinary applied plate metadata (`plate_index`,
  f32-widened layer height, wall loops, sparse infill density).
- Keep the CLI's existing `-51` classification and `got error when validate:`
  diagnostic; do not add a new failure family.

## Deferred boundaries

- Existing option-range and selector validation stays in
  `effective_config::selector_validation`; this guard does not replace it.
- Mixed-slot expansion, wipe-tower footprint and estimation changes remain with
  their existing owners.
- Other wipe-tower validation checks (`Print.cpp:2452` onward) remain outside
  this slice.
- No change to G-code emission, tool ordering, warnings, or belt-purge towers.

## Verification contract

Patch the committed
`tests/parity/mixed-filament-runtime/gradient-tower.3mf` at test runtime only.
With `wipe_tower_filament` set to the mixed slot (`"3"`), Native and Ares must
both exit 205, match the full `result.json` modulo wall-clock fields, emit the
exact one-line stderr diagnostic, and write no G-code; the public validation API
must return the same structured `Validate` error. With the selector set to a
physical slot (`"2"`), Native and Ares must both succeed and keep complete
ordered G-code parity with only the generator identity normalized.
