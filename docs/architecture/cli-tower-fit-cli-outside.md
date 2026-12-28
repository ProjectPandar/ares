# CLI prime-tower fit uses the CLI plate-outside check

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `OrcaSlicer.cpp:6480-6512` fits every sliced plate's stored prime-tower
  position with `PartPlate::estimate_wipe_tower_polygon` and calls
  `ConfigOptionFloats::set_at` (`Config.hpp:451-474`) only when the estimated
  footprint has a non-zero width and depth.
- `PartPlate.cpp:3076-3110` (`get_extruders`) collects a plate's filaments
  only from objects with an instance wholly inside the plate
  (`contain_any_instance_totally`, `:4494-4521`), which reads
  `instance_outside_set` populated by `check_outside` (`:4524-4612`).
- The CLI `PartPlateList` has no plater (`OrcaSlicer.cpp:4699` loads plate
  data with `m_plater == nullptr`), so `check_outside` skips resolved config
  regions and uses the legacy `m_exclude_bounding_box` built from
  `bed_exclude_area` (`:4351,4459`; `PartPlate.cpp:5159-5161`).
- When no object counts as wholly inside the plate, `get_extruders` returns
  no filaments and `WipeTowerEstimate.cpp:99-157` returns an empty footprint;
  the fit loop skips `set_at`, so `wipe_tower_x`/`wipe_tower_y` keep their
  saved single entry instead of being padded to one entry per plate.
- `PartPlate.cpp:8690` (`load_from_3mf_structure`) always ends with
  `reload_all_objects()`, which rebuilds plate membership from loaded object
  indices; saved `<model_instance>` ids that do not resolve to a loaded object
  (for example an object whose 3D model has no `id`) therefore do not leave a
  plate empty.
- `Print.cpp:1661-1739` validates the estimated tower body/brim against the
  printable area, and `Print.cpp:5628-5635` re-checks the exact generated
  footprint; both see the position written by the fit loop.

## Ares boundary

- `crates/ares-core/src/plater/plate_list.rs` (the command-line flag on
  `PlateList`, consumed by the single `outside` path)
- `crates/ares-core/src/plater/plate_list/wipe_tower.rs` (`footprint`,
  `footprint_for_extruders`, `counted_height`)
- `crates/ares-core/src/plater/plate_list/extruders.rs` (`plate_extruders`,
  `contains_any_totally`, `contains_totally`)
- `crates/ares-core/src/plater/plate_list/outside.rs` (`outside` branches on
  the plate list's command-line ownership)
- `crates/ares-core/src/plater/slice_tower_fit.rs` (marks its session
  command-line-owned for the slice-time fit and shrink-2 tower bounds)
- `crates/ares-core/src/plater/initial_plate.rs` (`initialize_slice_plates`
  reloads plate membership when a saved instance identity does not resolve to
  a loaded object/instance)

## Included behaviour

- The CLI fit estimates the tower with the CLI plate-outside pass: resolved
  config regions are skipped and the legacy exclusion boxes apply, matching
  `m_plater == nullptr` in the original.
- Saved projects whose legacy exclusion boxes exclude every object estimate
  an empty footprint, so the fit loop does not call `set_at` and the G-code
  config block keeps `; wipe_tower_x = 15` / `; wipe_tower_y = 220`.
- Saved projects whose objects are wholly inside under the CLI pass keep
  fitting and writing the positions, including padding `wipe_tower_x`/`_y`
  to one entry per plate as the original does when it really writes them.
- A saved project with a single `0x0` bed exclusion (no legacy box) and a
  stored tower at `y = 220` on a 220 mm bed now estimates a non-empty
  footprint and fits the tower before validation, so
  `3mf-import-attribute-defaults/object-id-missing.3mf` and
  `3mf-import-production-components/build-item-p-path-control.3mf` slice
  like the original instead of refusing with exit 192.
- A saved project whose 10-point `bed_exclude_area` legacy boxes exclude
  every object (`saved-many-plates/smaller-saved-bed.3mf`) now skips the
  fit, so its tower stays at `y = 220` on a 200 mm bed and validation
  refuses with exit 192 and the original's collision message.
- A saved plate record that references a missing object id
  (`3mf-import-attribute-defaults/object-id-missing.3mf`) reloads membership
  from geometry, so its object is on the plate and the fit clamps the tower
  to `{15, 180.313}` before `Print.cpp:1661-1739,5628-5635` validation.

## Deferred

- The GUI tower estimate keeps its resolved-region outside pass.
- No change to `recenter.rs`'s stored-anchor translation or padding when a
  bed shrink or translation actually writes the position.

## Failure modes

- Using the resolved-region pass in the CLI fit treats objects inside a
  plate whose saved `bed_exclude_area` only the legacy boxes cover as
  present, produces a non-empty footprint, and calls `set_at` for every
  plate. `set_at` pads the short vector by repeating the first entry, so the
  header becomes `wipe_tower_x = 15,15` and `wipe_tower_y = 220,220` where
  the original writes the single saved entry.
- The same wrong outside pass leaves a single-point `0x0` exclusion's
  objects out of the footprint on the two false-refusal fixtures, or keeps
  an excluded smaller-bed project's objects in the footprint so its tower is
  fitted inside the 200 mm bed where the original refuses it.
- Preserving an unresolved saved plate identity leaves the plate's instance
  set empty, so the fit returns `None`, the stored `y = 220` tower stays
  outside the 220 mm bed, and validation reports the false exit 192 refusal
  instead of the original's fitted `y = 180.313` slice.
