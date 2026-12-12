# Top-level arranged multi-input `--convert-unit` (merged decision, STL inputs)

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp::run`:

- `:4040-4055`: when several models were loaded, their objects are
  copied into one merged `Model` before the action dispatch. Every
  later transform sees that single merged model.
- `:4961-4972`: the `convert_unit` transform loops the models;
  `looks_like_saved_in_meters()` converts via
  `convert_from_meters(true)`, *else if*
  `looks_like_imperial_units()` converts via
  `convert_from_imperial_units(true)`. The else-if is observable: a
  merged inch+meter input converts the meter objects and leaves the
  inch objects unchanged.
- `:5619` (the `need_arrange` block) and the `export_stl` /
  `export_stls` actions at `:6398-6412`: the arranged placement and
  both STL exports consume the same converted merged model; there is
  no arranged-only conversion branch.

`src/libslic3r/Model.cpp`:

- `:976` / `:1016`: `volume_threshold_inches = 8.0`,
  `volume_threshold_meters = 0.008`.
- `:978` / `:1018`: `looks_like_imperial_units()` /
  `looks_like_saved_in_meters()` — true when any object volume is
  below the threshold.
- `:1003` / `:1030`: `convert_from_imperial_units(bool)` /
  `convert_from_meters(bool)` — with `only_small_volumes=true` only
  objects below the threshold scale (`25.4f` / `1000`).

## Ares destination

- `crates/ares-core/src/project/export_stl.rs`:
  `export_stls_arranged_inner` decides the unit once over every
  input, reusing the merged decision already used by the raw route
  in `export_models`: with conversion requested, collect the solid
  volume of every input first, then
  `StlUnit::infer_from_solid_volumes` picks meters when any volume
  is below `0.008`, else inches when any volume is below `8.0`, else
  no conversion. An input scales only when its own solid volume
  infers to that merged unit; the chosen unit is applied to both
  loaders (`geometry::load` for the export mesh and
  `ImportedStl::convert_to_millimeters` for the arrange model), so
  the two cannot disagree. The per-input helper
  `geometry::infer_unit` has no remaining caller and is removed.
- `crates/ares-cli/src/export_stl.rs`: no change; singular and
  plural arranged dispatch already reach this core path for
  all-STL inputs.

## Included behavior

- Top-level `--export-stl` with several STL inputs on the default
  arranged route plus `--convert-unit`: inch+meter converts the
  meter input only, whole-file byte-compared against Native in both
  lanes (official and seeded).
- Top-level `--export-stls DIR` with the same flags and inputs: same
  merged decision, same bytes in the plural directory.
- `--orient 1 --convert-unit` on the arranged route with an
  inch tower plus a meter cube: the tower is oriented and left
  unconverted, the meter cube converts, byte-compared in both lanes.
- Controls that already match: inch+cube and meter+cube on the
  arranged route keep converting per the merged decision.

## Deferred behavior

- `--orient` with `--arrange 0` (raw oriented placement).
- Non-STL inputs on singular/plural arranged routes (OBJ, plain/BBL
  3MF, STEP).
- Multi-shell STL files: upstream thresholds are per object; Ares
  infers from the whole-file solid volume, as on the raw and
  single-input conversion routes.
- Slice-subcommand `--export-stl(s)` flags: separate adapter path.

## Fixtures

Witnesses generate synthetic single-solid STL boxes in-test (inch
1^3, meter 0.1^3, millimetre 10^3, inch tower 0.5x0.5x6.0) beside
the existing arranged `export_stl` tests. Native outputs are
produced at run time only; no Native bytes are committed.
