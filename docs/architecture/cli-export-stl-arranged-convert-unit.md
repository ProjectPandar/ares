# Top-level `--export-stl` arranged `--convert-unit`

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/OrcaSlicer.cpp::run`:

- `:1545`: `need_arrange` initialises to `true`; non-BBL-3MF loading forces it
  again at `:1926` and calls `ensure_on_bed()` per object at `:1978`, grounding
  the instance before any transform runs (`ModelObject::ensure_on_bed`,
  `Model.cpp:1896`).
- `:4961-4972` (`convert_unit` transform arm, argv order, before the arrange):
  each model is tested once — `looks_like_saved_in_meters()` ->
  `convert_from_meters(true)`, else `looks_like_imperial_units()` ->
  `convert_from_imperial_units(true)` (`Model.cpp:1018`, `:1030`, `:978`,
  `:1003`).
- `:1991` (`ModelObject::scale_mesh_after_creation`, `Model.cpp`): scales the
  volume geometry and the volume offsets, **not** the instance offsets. So the
  grounded instance offset computed at load (`:1978`) is left numerically
  unchanged by conversion; the instance translation the arrange later reads
  still carries that unscaled ground offset, while the arranged footprint is
  computed from the scaled geometry.
- `:5343-5346`, `:5619`: with `need_arrange` set, the (converted) models are
  arranged before any action runs; arrange params take
  `allow_rotations`/`align_to_y_axis` at `:5964`, `:5978-5981`.
- `:6398-6404`, `:8332-8365`: the `export_stl` action then bakes the arranged
  instance transform into the exported vertices via `store_stl` (`:8358`,
  `Format/STL.cpp:53`).

Grounded-offset risk, checked against those lines: upstream scales volume
geometry but not instance offsets, so after conversion the instance keeps its
pre-conversion ground offset (a few units in the source unit, e.g. `1.0` for a
1-unit cube) while its geometry is `25.4`/`1000`x larger. The arrange reads the
instance translation as the starting point, but on this arm the arranged
result replaces that translation wholesale, so the unscaled residual must not
leak into the exported vertices.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct` (top-level singular arm
  only): drop only the `arrange_default && args.convert_unit` refusal. The
  existing guard `args.convert_unit && (plural || inputs.len() != 1)` stays,
  so arranged conversion remains single-STL-input only.
- `ares_core::export_stls_arranged` gains a sibling
  `export_stls_arranged_with_unit_conversion` entry (single STL input,
  loaded presets) beside it in
  `crates/ares-core/src/project/export_stl.rs`. The unit is inferred **once**
  per input in core from the one solid-volume computation
  (`StlUnit::infer_from_solid_volume`), and that single `Option<StlUnit>` is
  applied to both loaders: the export mesh via
  `geometry::load(input, filename, unit)` (which scales centered vertices and
  the mesh center, `geometry.rs:134`) and the arrange model via
  `ImportedStl::convert_to_millimeters(unit)`
  (`project/domain/stl_units.rs:149`). The two loaders therefore cannot
  disagree about the unit.
- Grounded-offset handling: `Mesh::imported` grounds the export mesh in the
  *unconverted* space (`placement_offset()==-min_z` of the raw vertices), and
  `geometry::stl` then scales the centered vertices and the mesh center
  while leaving that offset untouched — the export-side mirror of `:1991`
  (volume geometry scaled, instance offset not). `placed_vertices` restores
  the converted raw vertex (`centered_scaled + center_scaled`), and the
  arranged delta subtracts the same `placement_offset()` that
  `apply_placement_delta` adds, so the exported vertex is exactly
  `raw_scaled + arranged_translation`: the unscaled load-time ground offset
  cancels algebraically and cannot leak a residual into the output. The
  arrange-model side mirrors upstream the same way: `ImportedStl::read`
  grounds `instance_transform` before conversion (`:1978`), and
  `convert_to_millimeters` scales only the volume (`:1991`). The inch/meter
  witnesses below pin this byte-exactly against Native.

## Included behavior

- Single-input top-level `--export-stl` with omitted/auto `--arrange` and
  `--convert-unit` exports the converted, default-arranged placement,
  byte-compared against Native in both lanes (official and seeded) with
  explicit machine/process/filament presets:
  - inch witness: tracked `cube10.stl` geometry scaled x0.1 (1 mm cube,
    |volume| 1, imperial) converts to a 25.4 mm cube;
  - meter witness: the same geometry scaled x0.01 (0.1 mm cube, |volume|
    0.001, meters) converts to a 100 mm cube;
  - no-conversion control: the unscaled 10 mm cube (|volume| 1000, above
    both thresholds) is exported arranged and unscaled.
- Explicit `--arrange 0 --convert-unit` keeps today's raw converted route
  byte-identical (existing controls in `cli_convert_unit.rs` unchanged).
- `--convert-unit` with plural `--export-stls` or multiple inputs stays
  refused, as today.

## Fixtures

The scaled cube STLs are committed as input fixtures under
`tests/parity/export-stl-arranged-convert-unit/` (`inch.stl`, `meter.stl`),
generated from the tracked `tests/parity/cube10.stl` by scaling every vertex
coordinate by `0.1` (inch) / `0.01` (meter) in binary STL form; the spec's
thresholds are `Model.cpp:978` (imperial, volume < 8) and `:1018` (meters,
volume < 0.008). Native outputs are produced at run time only; no Native
bytes are committed.

## Loud refusals (unchanged, deferred with their upstream lines)

- `--allow-rotations` / `--align-to-y-axis` on the default-arrange arm stay
  refused (`OrcaSlicer.cpp:5964`, `:5978-5981`); arranging with a
  rotation-bearing result needs rotation baking in the STL writer.
- Non-translation-only arranged instances stay refused in core.
- Forced `--arrange 1` and `--orient` on this arm stay refused, as today.

## Deferred behavior

- Plural `--export-stls` and multi-input `--convert-unit` conversion.
- Rotation baking for `--allow-rotations` / `--align-to-y-axis`.
- Non-STL inputs on the arranged arm (extension dispatch unchanged).
