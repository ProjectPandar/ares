# Top-level `--export-stl` `--orient 1` with `--convert-unit` (singular, arranged route)

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/OrcaSlicer.cpp::run`:

- `:4961-4972`: the `convert_unit` transform loops all loaded models:
  models that look saved in meters convert via
  `convert_from_meters(true)`, models that look imperial convert via
  `convert_from_imperial_units(true)`. The checks are volume thresholds
  (`src/libslic3r/Model.cpp:976` inches below `8.0`, `:1016` meters below
  `0.008`).
- `:4973-5002`: the `orient` transform reads the `orient` config option:
  `0` inserts a requirement of `false` for every loaded object (`:4983`),
  `1` inserts `true` (`:4994`), and any other value leaves the
  requirement map untouched.
- `:5270-5288`: the requirement is executed before the arrange block:
  objects whose requirement is set are passed to
  `orientation::orient(o)` (`:5275-5279`). Conversion ran earlier, so
  orientation scores the converted mesh.
- `:5343-5346`: `oriented_or_arranged |= need_arrange`; the models are
  then arranged before any action runs. For STL inputs `need_arrange`
  starts armed (`:1545`, `:1926`).
- `:6398-6404` (`export_stl` action) then `CLI::export_models`
  (`OrcaSlicer.cpp:8349-8365`): per object `store_stl(path, model_object, true)`
  at `:8358`, writing the volume-and-instance-transformed mesh.

The two transforms are independent passes in a fixed order over the same
loaded models; there is no upstream interaction condition between them.
Measured composition: an inch-inferred tall tower (0.5x0.5x6, volume 1.5)
exports converted and upright at 12.7x12.7x152.4 with `--convert-unit`
alone, laid down unconverted at 0.5x6x0.5 with `--orient 1` alone, and
converted and laid down at 12.7x152.4x12.7 with both flags.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct` (top-level route):
  the orient refusal no longer carries its unit-conversion term; orient
  is refused only when the singular arranged route is not in use
  (`!arrange_default`). `--orient 2` threads `false`, matching the
  upstream no-op, so it composes with conversion the same way.
- The arranged dispatch already passes both flags onward:
  `export_stls_arranged_with_unit_conversion` is called with
  `args.orient` (`export_stl.rs:250-255`).
- `crates/ares-core/src/project/export_stl.rs`
  `export_stls_arranged_inner` (`:74`): per input it infers the unit,
  converts the export mesh and converts the arrange model
  (`convert_to_millimeters`, `:102`) before building the placement
  request that carries `orient` (`:118`), so orientation scores the
  converted model exactly as upstream. Oriented vertices fold the
  volume rotation under the instance matrix (`:142-146`). No core
  changes are part of this slice.

## Included behavior

- Single-input top-level `--export-stl --orient 1 --convert-unit` on an
  inch-inferred tall box exports the converted, laid-down arranged
  placement, byte-compared against Native in both lanes (official and
  seeded).
- `--orient 2 --convert-unit` on the same fixture matches the
  convert-only Native bytes in both lanes.
- Convert-only and orient-only controls on the same fixture keep
  passing unchanged.

## Deferred behavior

- `--orient 1` with `--arrange 0`, with or without `--convert-unit`:
  Native still orients on the raw route (execution at `:5270-5288` is
  independent of `need_arrange`), but the raw Ares route has no
  placement loader to score against; separate wiring, stays refused.
- Plural `--export-stls` with `--orient` or `--convert-unit`: the Ares
  plural route exports raw placements while Native arranges, so plural
  parity is blocked on the plural arrangement decision.
- Multi-input `--convert-unit`: the existing refusal for more than one
  input on this route stays.
- Slice-subcommand `--orient` / `--convert-unit`: separate adapter
  path, unchanged.
- Non-STL inputs (OBJ, 3MF, STEP) on the arranged route: separate
  loaders, unchanged.

## Fixtures

The witness uses a synthetic box generated in-test by the `export_stl`
test module (0.5x0.5x6, inch-inferred by volume) beside the existing
tower and lying boxes. Native outputs are produced at run time only;
no Native bytes are committed.
