# Negative volume with manual support on one belt placement

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with manual support, one placement, and one configured
filament slot whose volumes are one model part and one negative volume
must slice through the CLI and emit the same complete G-code stream as
Orca. The measured cutter intersects the part: on the cube fixture the
Native filament used drops from 572.59 mm without the cutter to
445.70 mm with it (85 layers in both), and the streams differ. Support
generation over subtracted layers is already exercised byte-identically
by the annotated negative+enforcer shape; this slice admits only the
unannotated manual-support composition.

`belt.rs` admission is a Rust admission shell with no upstream
counterpart: upstream applies negative-volume subtraction and manual
support independently, with no volume-count condition. The support
gate's `volumes().len() != 1` term exists only to bound the ported belt
shapes, and this slice narrows it for the measured shape.

## Upstream boundary

- `PrintObjectSlice.cpp:170-175,206,229` (`slice_volumes_inner`):
  model, negative and modifier volumes are sliced through the one
  shared transform, including the belt rotation from
  `BeltSliceStrategy::apply_preslice_transforms`; only XY compensation
  differs for negative volumes.
- `PrintObjectSlice.cpp:497-513` (`slices_to_regions`): a negative
  region subtracts (`diff_ex`) from every preceding non-negative
  region, independently of support settings.
- `GCode/BeltBackTransform.cpp:8-31`: the G-code back-transform inverts
  the pre-slice belt rotation per point, type-blind.
- `Model.hpp:355-361`: `NEGATIVE_VOLUME` is an independent volume
  type; no upstream validation refuses it combined with manual
  support on one object. `Print::validate` belt checks
  (`Print.cpp:2146-2163` area) contain no such refusal.
- GUI reachability: negative volumes are ordinary Plater part types
  saved in `3D/3dmodel.model` components and
  `Metadata/model_settings.config` parts; manual support, one
  placement, and one filament slot are ordinary settings.

## Rust destination

- `belt.rs` (support gate): beside `ordinary_multipart_grid`, a named
  condition admits exactly the measured shape — `volumes().len() == 2`
  with one model part and one negative volume, `placements == 1`, and
  `NormalManual` support. The style, painted-support and brim terms of
  the gate stay as they are, as does the one-slot clause in
  `belt/volume_admission.rs`. Negative subtraction itself is already
  ported in `region_slices/complex.rs`; no generation code changes.

## Remaining conditions and deferred upstream paths

- Modifier volume with manual support on this fixture: refused by the
  same gate term (Native accepts, 223662 bytes, 0 support moves) —
  separate premise; a modifier creates a real second region.
- Modifier with an enforcer: refused by `volume_admission` — separate
  premise.
- Two placements, multiple slots, blocker combinations, and two
  cutters with manual support stay refused.

## Verification

Native-compared parity tests on the tracked across fixture reduced to
one placement (manual support) with only a negative volume — the
measured offset cutter and a centered cutter twin — requiring
complete ordered-stream match in both reference modes; the
negative+enforcer case remains as control. The belt cohort runs in
both modes against the base with no pass-to-fail changes.
