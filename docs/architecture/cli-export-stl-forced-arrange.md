# Top-level `--export-stl` forced `--arrange 1` (singular)

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/OrcaSlicer.cpp::run`:

- `:1545`: `need_arrange` initialises to `true`. Non-BBL-3MF loading (STL
  and the other plain model formats) forces it again at `:1926`; only the
  BBL 3MF load branch clears it (`:1768`).
- `:5051-5066`: the `arrange` transform reads the `arrange` config option:
  `0` sets `need_arrange = false` (`:5057`), `1` sets `need_arrange = true`
  (`:5061`), any other value leaves the decision untouched ("auto").
- `:5343-5346`: `oriented_or_arranged |= need_arrange`; the models are then
  arranged (`:5619` global-arrange branch) before any action runs.
- `:6398-6404` (`export_stl` action) then `CLI::export_models`
  (`OrcaSlicer.cpp:8349-8365`): per object `store_stl(path, model_object, true)`
  at `:8358` (`Format/STL.cpp:53`), writing the instance-transformed mesh.

For every input the singular `--export-stl` route accepts (STL only, see
below), `need_arrange` is therefore already `true` before the arrange
transform is consulted: forced (`1`) re-sets the same value pure auto and
omitted arrange leave in place. Forced arrange is observably identical to
omitted/auto arrange on this route, in both the singular (`export_stl`,
`:6398`) and plural (`export_stls`, `:6405`) actions.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct` (top-level route): the
  forced-arrange refusal (`(args.arrange.forced(), "--arrange")`) applies
  only to the plural `--export-stls` arm. Singular forced arrange flows
  through the existing `arrange_default` path (`!plural && !disabled()`):
  the same core arranged export as omitted/auto arrange, including
  `--allow-rotations` / `--align-to-y-axis` handling and unit conversion.
  No second branch and no `ares-core` change.
- The slice-subcommand route keeps its own refusal; it is a separate
  adapter path with additional slice actions and is out of scope.

## Included behavior

- Single-input top-level `--export-stl --arrange 1` exports the arranged
  placement, byte-compared against Native in both lanes (official and
  seeded), using the same inputs as the default-placement witnesses.
- Forced arrange combined with `--allow-rotations` exports the rotated
  arranged placement on the tracked notched-90 fixture (small-bed presets,
  as in the rotation witnesses).
- Omitted-arrange and `--arrange 2` (auto) controls keep passing unchanged;
  explicit `--arrange 0` keeps today's raw route.

## Deferred behavior

- Plural `--export-stls` with forced arrange: Native arranges plural
  models identically with and without `--arrange 1`, but the Ares plural
  route currently exports raw placements, so accepting forced arrange
  there would claim parity the route does not have. Plural arrangement
  parity is its own slice.
- BBL 3MF inputs, where forced arrange differs upstream (`:1768` clears
  `need_arrange`, `:5061` sets it again): non-STL inputs stay refused on
  this route, so that case remains unreachable here.
- `--orient` (nonzero), plural/multi-input `--convert-unit`, and non-STL
  inputs (3MF, OBJ, STEP) on the arranged export route: separate slices,
  each with its own upstream transform/loader boundary.

## Fixtures

Default-placement witnesses use the synthetic tetra STLs generated in-test
by the existing `export_stl` test module. The rotation combination uses the
tracked `tests/parity/direct-stl-allow-rotations/notched-90.stl`. Native
outputs are produced at run time only; no Native bytes are committed.
