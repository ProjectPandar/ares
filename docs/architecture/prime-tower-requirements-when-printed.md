# Prime tower requirements follow the printed tower

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), upstream
`aadcff35` (`Check the prime tower requirements only when a tower is printed`):

- `Print.cpp:1983-2069`: `validate_wipe_tower_layering()` and
  `wipe_tower_certain_before_slicing()`. A tower is certain before slicing when
  wrapping detection is active with an exclude area, smooth timelapse is on, or
  the parts plus current-plate custom tool changes use more than one filament.
- `Print.cpp:2614`: pre-slice layering checks run only for a belt purge tower or
  when the wipe tower is certain; otherwise `_make_wipe_tower()` checks
  layering once tool ordering shows a tower is generated (`:5343-5346`).
- `Print.cpp:1327,1427-1467`: the pre-slice compacted tower check runs only when
  the tower is certain and rejects only objects within the nozzle or toolhead
  radius (`near_nozzle`/`near_body`). Distant objects are judged after slicing
  against the real tower height (`validate_compacted_wipe_tower_clearance`).
- `Print.cpp:3653` and `:3993`: fake tower state is reset per slice and the
  conflict check uses it only when a tower is generated. The Rust pipeline
  already builds the fake tower only from `schedule.has_wipe_tower`.

## Rust boundary

- `crates/ares-core/src/print/validate/tower.rs`:
  `wipe_tower_certain_before_slicing` mirrors the certainty rule using the
  plate's object filaments and current-plate tool changes; the pre-slice
  layering check is gated on belt purge or certain. The layering validation is
  reusable for the deferred case.
- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs`: after
  tool ordering is known, if a tower is planned and was not certain before
  slicing, run the same layering validation and return a slicing error with
  the validation message, matching `_make_wipe_tower()` throwing
  `SlicingError`.
- `crates/ares-core/src/print/validate/estimated_tower.rs` and
  `compacted_tower.rs` / `geometry.rs`: the estimated compacted tower check is
  gated on the same certainty; `allowed_rise` is split into a clearance result
  carrying `near_nozzle` and `near_body`; the pre-slice rejector skips objects
  outside both toolhead tiers, while the post-slice actual-extrusion check
  still applies the full rise limit against real tower height.

## Verification

`crates/ares-cli/tests/orca_parity/print_validation/prime_tower_requirements.rs`
runs official v2.5.5 and the CLI on projects derived from the repository
fixtures:

- a plate whose parts use one filament and only support would use the second,
  with no support generated: v2.5.0 refuses layering before slicing, v2.5.5
  slices without a tower;
- the same plate with an overhang that generates support on the second
  filament: v2.5.0 refuses before slicing (`-51`), v2.5.5 slices and then
  fails with the prime-tower layering slicing error (`-100`);
- "No sparse layers" with an object away from the tower whose tower keeps up:
  v2.5.0 refuses before slicing (`-64`), v2.5.5 slices;
- the same layout where the tower starts late: v2.5.0 refuses before slicing
  (`-64`), v2.5.5 refuses with the post-plan slicing error (`-100`).
