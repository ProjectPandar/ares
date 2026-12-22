# Belt By-object printing with marked purge objects

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/` unless stated otherwise.

## Decision

Admit belt projects that use By-object sequencing while one or more printable
objects carry the resolved `belt_purge_tower_object` marker, including when
`enable_belt_purge_tower` is on and multiple filament slots are configured.
Native only emits a warning for the multi-extruder By-object case and never
starts belt purge planning in By-object mode. The marked object slices as an
ordinary object; its marker keeps it brimless and does not reorder model
objects or shift their layer grids.

## Upstream boundary

- `Print.cpp:2238-2254` runs sequential clearance validation for By-object
  when several objects or instances exist. That validation is unchanged.
- `Print.cpp:2278-2286` records a warning, not an error, when a belt project
  has belt purge enabled, uses By-object sequencing, and uses more than one
  extruder.
- `Print.cpp:2304-2309` rejects more than one marked object only when belt
  purge is enabled; the existing validation diagnostic is unchanged.
- `BeltPurge.cpp:48-61` defines `has_belt_purge_tower`: belt printer, belt
  purge enabled, non-spiral mode, more than one configured `filament_diameter`
  entry, and a marked object.
- `Print.cpp:3614-3616` calls `_plan_belt_purge` only when
  `has_belt_purge_tower()` is true and the print sequence is not By-object.
  Consequently By-object skips alignment (`BeltPurge.cpp:85-138`) and purge
  allocation (`BeltPurge.cpp:146-183`).
- `GCode.cpp:3313-3347,3614-3617` orders By-object instances by model order
  and does not apply any purge-specific instance reordering.
- `PrintObject.cpp:1369-1376` keeps marked objects outside belt-brim
  generation. `PrintApply.cpp:1956-1959` still creates one PrintObject per
  belt placement, which is the existing multiple-marker count.

## Ares destination

- `project_slice/belt/admission.rs`: remove the By-object
  `sequential_admission::admits(marked_count)` refusal; keep the
  `purge_enabled && marked_count > 1` validation diagnostic and all other
  belt admission checks.
- `project_slice/belt.rs`: remove the `sequential_admission` module and delete
  `project_slice/belt/sequential_admission.rs`.
- `project_slice/belt/active_purge.rs`: run `align_active_purge_plans` only
  when the resolved config satisfies the `has_belt_purge_tower` conditions
  (belt printer, purge enabled, non-spiral, more than one configured logical
  filament, at least one marked object) and uses non-By-object sequencing.
- `project_slice/gcode_emit/layers/instances.rs`: compute `purge_source` only
  under the same active-planner predicate, so By-object and inactive cases
  keep model/chain ordering without forcing a marked object last.
- `project_slice/belt/brim/mod.rs` already excludes marked objects from belt
  brim; no change is needed there.

## Included behavior

- By-object belt projects with a marked purge object slice in both reference
  modes with purge enabled or disabled, one or multiple configured filament
  slots, and model/chain ordering matching Native.
- Marked objects remain brimless under an active belt brim, while unmarked
  objects keep their existing brim output.
- Multi-marked projects with belt purge enabled keep the existing validation
  error and no G-code.

## Deferred behavior

- No belt purge alignment, truncation, allocation, or purge G-code is added
  to By-object output; the planner remains skipped as upstream.
- The By-object multi-extruder warning text and GUI purge-tower generation are
  outside this slice. Sequential clearance, spiral mode, support, volume, and
  material admission rules are unchanged.
