# Negative volume with a support enforcer on one belt placement

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with manual grid support, one placement, and one
configured filament slot whose volumes are one model part, one negative
volume, and one support enforcer must slice through the CLI and emit
the same complete G-code stream as Orca. The enforcer-only shape on
the same fixture already slices byte-identically, and negative-volume
subtraction on belt placements is already exercised byte-identically
without support; this slice admits only the combination of the two on
one placement.

`volume_admission` in `belt/volume_admission.rs` is a Rust admission
shell with no upstream counterpart: upstream applies negative-volume
subtraction and enforcer contacts independently, with no
volume-combination condition. The predicate exists only to bound the
ported belt shapes, and this slice narrows it for the measured shape.

## Upstream boundary

- `PrintObjectSlice.cpp:497-510` (`slices_to_regions`): a negative
  region subtracts from every preceding non-negative region
  (`diff_ex`), independently of support annotations.
- `Support/SupportMaterial.cpp:1741-1762`: enforcer polygons from
  `annotations.enforcers_layers` add overhang contacts for the layer,
  independently of negative regions.
- `Model.hpp:355-361`: `NEGATIVE_VOLUME` and `SUPPORT_ENFORCER` are
  independent volume types; no upstream validation refuses their
  combination on one object.
- GUI reachability: negative volumes and support enforcers are
  ordinary Plater part types saved in `3D/3dmodel.model` components
  and `Metadata/model_settings.config` parts; manual support, one
  placement, and one filament slot are ordinary settings.

## Rust destination

- `belt/volume_admission.rs` (`admits_volumes`): the negative arm
  currently admits a negative volume only at `volumes.len() == 2` (or
  with two cutters/modifiers), and the annotation arm admits an
  enforcer only at `volumes.len() == 2` (or as an enforcer pair). The
  arm structure is per-volume-type, so admitting the combined shape
  forces one shared condition beside the existing pair conditions:
  len 3 with exactly one negative volume and one support enforcer on
  one placement. The existing `admits_support` check for the enforcer
  (manual Grid) stays in force, as does the one-slot clause.

## Remaining conditions and deferred upstream paths

- Negative volume with manual support and no enforcer on this fixture:
  refused by the support gate in `belt.rs` (`volumes.len() != 1` for
  unannotated objects), a separate admission question deferred to
  `PrintObjectSlice.cpp:497-510` with generation through the support
  gate.
- Support at a 90-degree belt rotation angle (`support_admission.rs`
  frame guard): deferred; the measured shape there emits no support
  motion, so it does not prove generation at that angle.
- Blocker combinations, two or more cutters with an enforcer,
  placements above one, and multiple configured slots stay refused.

## Verification

A Native-compared parity test on the tracked across fixture reduced
to one placement (manual support, one negative volume, one support
enforcer) requiring complete ordered-stream match in both reference
modes, with support motion present; the enforcer-only control on the
same fixture stays byte-identical, and the belt cohort runs in both
modes against the base with no pass-to-fail changes.
