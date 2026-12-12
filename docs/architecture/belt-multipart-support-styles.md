# Automatic support on multipart belt objects in every normal style

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project whose object has more than one volume, every volume a model
part, with automatic normal support (`normal(auto)`) enabled in the default
or snug style on one configured filament slot must slice through the CLI
and the public API and emit the same complete G-code stream as Orca. The
grid style on the same shape already slices; this slice extends the
multipart shape to the other two styles the normal generator admits. Both
witnesses are stock two-part belt projects re-saved through Orca, so the
committed fixtures carry support extrusion under the normal generator.

The belt support gate in `belt.rs` is a Rust admission shell with no
upstream counterpart: it admits the multipart shape only for the grid
style. This slice drops that style term for the measured shape only.

## Upstream boundary

- `PrintObject.cpp:5095-5127`: normal support generation dispatches per
  `PrintObject` through `PrintObjectSupportMaterial::generate`, with no
  volume-count or style condition on the object being generated.
- `PrintApply.cpp:1956-1959`: a belt printer forces each instance into its
  own `PrintObject`, so multipart objects generate support per placement
  object exactly as single-volume objects do.
- GUI reachability: multipart models are ordinary Plater objects with
  several parts; `normal(auto)` with the default or snug style and one
  filament slot are ordinary settings.

## Rust destination

- `belt.rs` (support gate): the multipart shape beside the single-volume
  term drops its grid-style requirement — `NormalAuto`, more than one
  volume, and every volume a `ModelPart`. The style, painted-support and
  brim terms of the gate stay as they are, as does `volume_admission`
  (which already admits all-model multipart objects). Normal automatic
  support generation on multipart objects is already ported; no
  generation code changes.

## Remaining conditions and deferred upstream paths

- Multipart objects whose volumes are not all model parts (cutters,
  modifiers, annotations) keep their existing gate terms.
- Manual and tree support on multipart objects stay refused by the gate
  terms for those shapes.
- Automatic support on multiple placements with more than one configured
  slot is the adjacent multi-placement condition, deferred to its own
  slice.

## Verification

Native-compared parity tests on the two re-saved stock fixtures in both
reference modes (default and snug styles, one slot), each requiring
complete ordered-stream match against Orca with support extrusion present
in the reference output. The belt cohort runs in both modes against the
base with no pass-to-fail changes.
