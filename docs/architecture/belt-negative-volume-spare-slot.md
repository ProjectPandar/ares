# Belt negative volume with a spare configured filament slot

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project whose volumes are model parts and negative volumes, with
exactly one used filament slot and additional configured but unused
slots, must slice through the CLI and emit the same complete G-code
stream as Orca. This covers the measured stock shape (one model part
and one negative volume on a single placement with a second configured
slot) and the same cutter applied to both copies of a two-placement
object. Negative subtraction on belt printers is already byte-proven at
base with one configured slot, on single placements and on both copies;
only the spare-slot admission is new.

The belt volume gate in `belt/volume_admission.rs` ends with a clause
that refuses more than one volume whenever slots are configured beyond
one, unless every volume is a model part (the unused-slot shape). A
negative volume beside the model part therefore refuses as soon as a
second filament is configured, even when that slot is never used.

## Upstream boundary

- `PrintObjectSlice.cpp:170-175` (`slice_volumes_inner`): model and
  negative volumes are sliced through the one shared transform,
  including the belt rotation.
- `PrintObjectSlice.cpp:482-513` (`slices_to_regions`): a negative
  region subtracts (`diff_ex`) from every preceding non-negative
  region, and a modifier partitions its parent region. The loop runs
  over volume regions with no condition on the configured filament
  inventory.
- `Model.hpp:355-361`: `NEGATIVE_VOLUME` is an independent volume
  type; no upstream validation refuses it combined with unused
  configured slots.
- GUI reachability: negative volumes are ordinary Plater part types,
  and configuring a second filament without assigning it to the object
  is an ordinary sidebar action. The GUI-saved project carries both.

## Rust destination

- `belt/volume_admission.rs`: widen the unused-slot shape in
  `admits_volumes` from model-parts-only to nonempty model-part and
  negative volumes, keeping every other term unchanged: one nozzle,
  a single used slot within the configured range, and for multiple
  placements the by-layer copies with default region overrides shape.
  The negative-volume arm, the annotation arms, and support admission
  keep their current conditions, so enforcer/blocker combinations with
  spare slots stay refused. Negative subtraction itself is already
  ported in `region_slices`; no generation code changes.

## Remaining conditions and deferred upstream paths

- [Modifiers with spare slots](belt-modifier-spare-slot.md) are admitted
  on one placement with one nozzle and one used filament. Multiple
  placements with modifiers and spare slots remain deferred.
- Support enforcer/blocker volumes with spare configured slots: the
  annotation arms and the final clause refuse exactly as at base.
- Multiple used slots with negative volumes: the single-used-slot term
  of the unused-slot shape still refuses; multi-material subtraction
  ordering is unchanged.
- Copies containing a cutter still require default region settings on
  every volume. The [per-part wall count](belt-multipart-unused-filament.md)
  exception applies only when all volumes are model parts.
