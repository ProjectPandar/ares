# Top-level raw plain 3MF `--export-stl` with `--convert-unit`

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/OrcaSlicer.cpp:4961-4972` runs the `convert_unit` transform
over every loaded model (`m_models`), meters first
(`looks_like_saved_in_meters` -> `convert_from_meters(true)`), else
imperial (`looks_like_imperial_units` ->
`convert_from_imperial_units(true)`), before orient and before
`--arrange 0` skips the arrange block (`:5051-5066`, `:5057`) and
`:6398-6412` exports STL. There is no input-format condition.

`src/libslic3r/Model.cpp`: `volume_threshold_inches = 8.0` (`:976`),
`looks_like_imperial_units` (`:978-1000`) and
`convert_from_imperial_units` scaling only sub-threshold objects by
`25.4f` (`:1003-1013`); `volume_threshold_meters = 0.008` (`:1016`),
`looks_like_saved_in_meters` (`:1018-1028`) and
`convert_from_meters` scaling by `1000` (`:1030-1041`);
`scale_mesh_after_creation` (`:1991-1998`) scales volume geometry
and volume offsets, not instance offsets. Thresholds are strict
`<`: a solid volume of exactly 0.008 converts as imperial, exactly
8.0 does not convert. Both boundaries are measured witnesses below.

## Ares destination

The unit decision is the existing STL convert-unit path, reused
unchanged: `StlUnit::infer_from_solid_volume(s)` (meters < 0.008,
else imperial < 8.0, else none;
`crates/ares-core/src/project/domain/stl_units.rs:19-28`) and the
merged per-input decision in `export_models`. No plain-only copy of
the decision is added.

- `crates/ares-core/src/project/export_stl/geometry.rs`:
  - `solid_volume` dispatches by filename extension: `.stl` keeps
    `crate::stl::load_closed`; `.3mf` loads the plain subset (the
    accepted `plain()` loader) and returns the single mesh's
    absolute signed volume computed in f64 from the f32 vertices
    (shared with the winding-flip test in `orient_imported_mesh`).
    Multi-object plain files are unsupported on this route.
  - `load` admits `.3mf` with `unit: Option<StlUnit>`; `plain()`
    threads the unit through. When `Some`, the single mesh's
    (already centered) vertices are scaled by the f32 millimeter
    scale and `unit_converted` is set, so placement uses the same
    two-round restoration as STL conversion
    (`geometry.rs:106`). Measured Native plain placement is scaled
    centered geometry plus the unscaled center/offset (e.g. a
    0.1^3 plain cube exports at min -49.95, where the STL route
    grounds at 0): the plain center/offset is not scaled.
    `None` is unchanged.
- `crates/ares-cli/src/export_stl.rs::run_direct`: the
  `--convert-unit` refusal (`:164-167`) admits exactly the singular
  raw plain case (`--arrange 0`, one `.3mf` input, not plural).
  The `blocked` guard (`:88-92`) already admits raw singular
  `.3mf`. Plural, multi-input, default-arranged and orient
  combinations keep today's refusals.

## Included behavior

Witnesses are byte-compared against Native in both lanes (official
and seeded), including stderr, the complete file inventory, and
`report/result.json` modulo time fields. Test inputs are generated
in-test as minimal plain 3MF packages (one box object, object name
per case), built with the zip writer the suite already uses:

- `plain.3mf` object `cube` 10^3 (volume 1000): `--arrange 0
  --convert-unit` exports unchanged.
- 1^3 (volume 1): imperial, exports 25.4^3 at min -12.2.
- 0.1^3 (volume 0.001): meters, exports 100^3 at min -49.95.
- 0.2^3 (volume == 0.008): imperial, exports 5.08^3 at min -2.44.
- 2^3 (volume == 8): no conversion, exports 2^3 at min 0.

No witnesses assert refusals: arms Native accepts but Ares does not
yet port are deferred behavior, not pinned states.

## Deferred behavior

- Multi-object plain `--convert-unit` (Native converts per object;
  needs per-mesh volumes) and plural/multi-input plain convert.
- Plain 3MF on the default arranged route, with or without
  `--convert-unit`, and plural plain arranged (needs a non-STL
  arranged loader; plural plain currently exports raw).
- `--orient` with plain inputs (volume-rotation composition over
  plain geometry).
- OBJ inputs everywhere (no parser in either loader); STEP and
  other dispatched formats; slice-subcommand export flags
  (separate adapter path).

## Scope limits

Top-level singular `--export-stl --arrange 0 --convert-unit` on a
plain metadata-free single-object 3MF (the `check_plain_xml`
subset) only. Everything above stays refused loudly.
