# Top-level raw multi-input `--convert-unit` (`--arrange 0`, STL inputs)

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
- `:5051-5066`: the `arrange` transform: `0` clears `need_arrange`
  (`:5057`), so the export keeps the raw imported placement.
- `:6398-6412`: the `export_stl` and `export_stls` actions differ only
  in the output directory; both call `export_models(IO::STL[, dir])`
  (`:8332-8370`, per object `store_stl(path, model_object, true)`).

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

- `crates/ares-cli/src/export_stl.rs::run_direct`: the raw
  `--convert-unit` refusal (`:165`) narrows from
  `plural || inputs.len() != 1` to "not all inputs are STL", and the
  raw dispatch converts every input instead of only the first.
  Singular non-STL is already refused by the extension guard above
  this point; plural non-STL raw conversion stays refused.
- `crates/ares-core/src/project/export_stl.rs`: a multi-input
  conversion entry beside the single-input one, both delegating to
  `export_models`. With conversion requested, `export_models`
  collects the solid volume of every input first and decides the unit
  once over that slice — meters when any volume is below `0.008`
  (converting only those), else inches when any volume is below
  `8.0` (converting only those), else no conversion — mirroring
  `Model.cpp:976,978,1003,1016,1018,1030` with the thresholds already
  used by `StlUnit::infer_from_solid_volume`. Mesh loading and scaling
  per input are unchanged. The arranged inner keeps its current
  per-input inference.

## Included behavior

- Top-level `--export-stl` with several STL inputs and `--arrange 0`
  plus `--convert-unit`: each input converts under the single merged
  decision (meter-scale inputs convert when any input is meter-scale;
  otherwise imperial-scale inputs convert), whole-file byte-compared
  against Native in both lanes (official and seeded).
- Top-level `--export-stls DIR` with the same flags and inputs: same
  merged decision, same bytes in the plural directory.
- Single-input raw conversion and multi-input raw export without
  `--convert-unit` are unchanged.

## Deferred behavior

- `--orient` with `--arrange 0` (singular or plural, with or without
  `--convert-unit`): Native orients on the raw route
  (`:4973-5002`, `:5270-5288`); the Ares raw route has no oriented
  placement, so it stays refused.
- Non-STL inputs on this route (OBJ, plain/BBL 3MF, STEP): singular
  inputs stay refused by the extension guard; plural non-STL raw
  conversion stays refused. Native loads these formats; parity needs
  their loaders in the export model.
- Mixed inch+meter inputs on the arranged route: the arranged inner
  infers per input today; aligning its decision with the merged
  meters-first rule is a separate slice.
- Multi-shell STL files: upstream thresholds are per object; Ares
  infers from the whole-file solid volume, as on the accepted
  single-input and arranged conversion routes.
- Slice-subcommand `--export-stl(s)` convert/orient/arrange: separate
  adapter path, unchanged.

## Fixtures

Witnesses generate synthetic single-solid STL boxes in-test (inch
1^3, meter 0.1^3, millimetre 10^3) beside the existing `export_stl`
tests. Native outputs are produced at run time only; no Native bytes
are committed.
