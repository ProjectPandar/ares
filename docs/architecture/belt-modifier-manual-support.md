# Modifier volume with manual support on one belt placement

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with manual support, one placement, and one configured
filament slot whose volumes are one model part and one parameter
modifier must slice through the CLI and emit the same complete G-code
stream as Orca. The main witness carries region overrides
(`wall_loops`, `sparse_infill_density`) inside the modifier and is not
a no-op: on the cube fixture Native filament used rises from
572.59 mm without the modifier to 728.96 mm with the overrides
(85 layers in both). A no-override twin and a partly-overlapping
modifier are secondary witnesses.

The belt support gate in `belt.rs` is a Rust admission shell with no
upstream counterpart: upstream partitions modifier regions
independently of support settings, with no volume-count condition.
This slice narrows the gate's `volumes().len() != 1` term for the
measured shape only.

## Upstream boundary

- `PrintObjectSlice.cpp:170-175,206` (`slice_volumes_inner`): model,
  negative and modifier volumes are sliced through the one shared
  transform, including the belt rotation from
  `BeltSliceStrategy::apply_preslice_transforms`.
- `PrintObjectSlice.cpp:482-496` (`slices_to_regions`): a modifier
  region intersects its parent region and subtracts itself from it,
  carrying its own region configuration, independently of support.
- `GCode/BeltBackTransform.cpp:8-31`: the G-code back-transform
  inverts the pre-slice belt rotation per point, type-blind.
- `Model.hpp:355-361`: `PARAMETER_MODIFIER` is an independent volume
  type; no upstream validation refuses it combined with manual
  support on one object.
- GUI reachability: modifier volumes are ordinary Plater part types
  saved in `3D/3dmodel.model` components and
  `Metadata/model_settings.config` parts with per-part metadata
  overrides; manual support, one placement, and one filament slot are
  ordinary settings.

## Rust destination

- `belt.rs` (support gate): beside `ordinary_multipart_grid` and the
  negative-manual condition, a named bool admits exactly the measured
  shape — `volumes().len() == 2` with one model part and one
  parameter modifier, `placements == 1`, and `NormalManual` support,
  computed in `belt/support_admission.rs`. The style,
  painted-support and brim terms of the gate stay as they are, as
  does `volume_admission` (which already admits modifiers). Modifier
  partitioning itself is already ported in
  `region_slices/complex.rs`; no generation code changes.

## Remaining conditions and deferred upstream paths

- Modifier with a support enforcer: refused by `volume_admission` —
  separate premise.
- Two placements, multiple slots, blocker combinations, and a
  modifier beside a negative volume with manual support stay refused
  by the gate terms for those shapes.

## Verification

Native-compared parity tests on a single-placement manual-support
cube fixture in both reference modes: the override witness (with the
Native filament-used difference against the no-modifier control
asserted in the test), the no-override twin, and a partly-overlapping
override case, each requiring complete ordered-stream match. The
belt cohort runs in both modes against the base with no pass-to-fail
changes.
