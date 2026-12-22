# CLI mixed-filament bed-exclusion expansion (layered `Print::validate`)

Source-cited Rust port of the mixed-filament branch of
`colliding_bed_exclusion` in OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Rust destination:
`crates/ares-core/src/print/validate/layered_exclusion.rs`
(`validate_per_filament`), reusing `expand_mixed_filaments` and
`parse_mixed_components` already ported in
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/estimate.rs`
(`FilamentMixer.cpp:172-187,520-537`). This spec is the slice boundary;
no code in this commit.

## Upstream boundary

- `colliding_bed_exclusion` (`Print.cpp:170-216`):

  1. Legacy keep-outs: any non-collision region of the first extruder
     group intersecting the instance collides for every nozzle
     (`:180-182`).
  2. Auto filament-map mode on a BBL printer (`:186-201`): blocked only
     when the instance intersects a collision volume on every extruder.
  3. Otherwise (`:203-216`) expand the object's printing extruders
     through `expand_mixed_filaments`:
     ```
     expand_mixed_filaments(print_object.printing_extruders(),
         print.config().filament_is_mixed.values,
         print.config().filament_mixed_components.values)
     ```
     then resolve each resulting filament id through
     `bed_exclusion_extruder_for_filament`
     (`PrintConfig.cpp:14158-14180`,
     `automatic_map_resolved=true`) and return on the first extruder
     whose collision volumes intersect.
- `expand_mixed_filaments` (`FilamentMixer.cpp:520-537`) replaces each
  mixed slot with the component ids parsed by
  `parse_mixed_components` (`FilamentMixer.cpp:172-187`): comma
  separated, `std::stoi` prefix parse, non-negative only, then
  `component - 1` when `>= 1`, and finally sorts and deduplicates the
  expanded ids. A non-mixed slot, or a mixed slot with no matching
  component entry, contributes itself.
- `PrintObject::printing_extruders` (`PrintObject.cpp:4586-4602`)
  collects object extruders (1-based model values converted to 0-based
  filament ids), adds fixed support/interface filaments when support is
  enabled, defaults to `[0]` when empty, and sorts/deduplicates.
- Callers: layered validation at `Print.cpp:1625-1638`, sequential
  validation at `Print.cpp:951`. Errors map to
  `CLI_OBJECT_COLLISION_IN_LAYER_PRINT` (-64) / exit 192 as already
  documented in `cli-bed-exclusion-collision.md`.
- `get_bed_excluded_regions_by_extruder` (`PrintConfig.cpp:14182-14261`)
  and the prism intersection are already ported and unchanged by this
  slice.

## Ares boundary

- `layered_exclusion.rs::validate_per_filament` already ports the legacy
  keep-out branch, the per-filament extruder resolution
  (`bed_exclusion_extruder_for_filament`), the prism intersection and
  the message/exit mapping. Today, when collision volumes are
  configured and any used filament has `filament_is_mixed = 1`, it
  returns `SliceError::UnsupportedProjectFeature("mixed filament
  bed-exclusion expansion")`.
- `expand_mixed_filaments` and `parse_mixed_components` are already
  ported in `wipe_tower/estimate.rs` and used by
  `effective_config/shrinkage.rs`; they are the same upstream functions
  and are reused directly.
- Raw `filament_is_mixed` / `filament_mixed_components` values are read
  from `project.documents().project_settings_raw` the same way as
  `shrinkage.rs`.

## Included behaviour

- Remove the `UnsupportedProjectFeature` refusal. In
  `validate_per_filament`, after `append_object_filaments` collects the
  object's used filament ids (0-based), build the `filament_is_mixed`
  bool list (`"1"` or `"true"` per slot) and the
  `filament_mixed_components` string list (`[""]` default when the key
  is absent, matching `shrinkage.rs` and the config default), then run
  `expand_mixed_filaments` before resolving each filament through
  `collision_extruder`.
- Mixed expansion applies on every non-auto+BBL path (including non-BBL
  automatic mode) exactly as upstream: the auto+BBL branch stays
  untouched and still checks all extruders without expansion.
- The first colliding extruder still returns the existing
  `SliceError::LayeredPrintCollision` message
  `"{name} intersects a collision volume for extruder {id}."`
  (1-based) with the same exit mapping.
- Both Native lanes gain public witnesses derived from the tracked
  `tests/parity/mixed-filament-runtime/type2-fit-interior.3mf` fixture
  (Ender-3 stock profiles, ByLayer, shared collision volumes, mixed slot
  3 with components `2,1`): a near-miss collision volume that Native
  slices at rc 0, and a full-bed collision volume that Native refuses
  with exit 192 naming extruder 1.

## Deferred behaviour

- `print_object.printing_extruders()`'s fixed support/interface
  filament additions and the `[0]` default when empty: existing
  per-filament collection (`append_object_filaments`) is unchanged.
- Print-time exclusion geometry (`ExclusionVolumeGeometry`) and
  brim-area expansion (`Brim.cpp:455-485`), which consume the same
  collision volumes during slicing and brim generation, remain
  deferred to a separate slice.
- Motion-side exclusion-volume travel avoidance
  (`GCode/ExclusionVolumeTravelAvoidance.cpp`, `GCode.cpp:2858,8399,
  10438-10619`) and its gate on toolchange position capture and
  synchronization (`GCode.cpp:8397-8430`) remain deferred (roadmap P3).
  Any collision volume makes Native's travel-avoidance state non-empty,
  which changes its toolchange wipe-retraction splits. The near-miss
  witness therefore compares admission, stderr, output inventory and
  `result.json`; whole-stream mixed-filament G-code parity without
  collision volumes stays covered by the existing fixture witness.
- GUI exclusion-volume preview and the auto-BBL grouping policy remain
  untouched.
- Sequential-port alignment remains as documented in
  `cli-bed-exclusion-collision.md`.
