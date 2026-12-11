# Top-level plural `--export-stls` on the arranged route (STL inputs)

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp::run`:

- `:1545`: `need_arrange` starts armed. `:1926`: the non-3MF (STL) load
  branch sets it true.
- `:4961-4972`: the `convert_unit` transform loops all loaded models;
  meter-saved models convert via `convert_from_meters(true)`, imperial
  via `convert_from_imperial_units(true)`.
- `:4973-5002`: the `orient` transform: `0` inserts requirement `false`
  (`:4983`), `1` inserts `true` (`:4994`), other values leave the map
  untouched. Executed before arrange at `:5270-5288`.
- `:5051-5066`: the `arrange` transform: `0` clears `need_arrange`
  (`:5057`), `1` sets it (`:5061`), other values leave it unchanged.
- `:6398-6404` (`export_stl`) and `:6405-6412` (`export_stls`): the two
  actions call `export_models(IO::STL[, dir])` after
  transforms/orient/arrange; they differ only in the output directory
  (`:8332-8370`: per object `store_stl(path, model_object, true)`).

There is no upstream plural branch: `m_models` is the merged collection
for every input, and both actions run the same pipeline. Measured
Native plural bytes equal the singular multi-input arranged bytes in
the plural directory.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct`: remove the `!plural`
  split for STL inputs. `arrange_default` becomes
  `!args.arrange.disabled() && all inputs are STL` (singular non-STL is
  already refused by the extension guard above this point; plural
  non-STL keeps today's raw route, see deferred behavior).
- The forced-arrange and convert-unit refusals lose their plural
  clauses insofar as the arranged route admits them: forced arrange is
  accepted on the arranged route (singular and plural), convert-unit
  stays refused where the raw route would handle it — multi-input or
  plural without the arranged route (`--arrange 0` raw conversion of
  several inputs is deferred; single-input raw conversion is already
  accepted). The orient refusal already keys on `!arrange_default`, so
  plural orient rides the arranged route unchanged.
- `crates/ares-core/src/project/export_stl.rs`
  `export_stls_arranged_inner` already handles multi-input,
  conversion, and orientation; no core changes are part of this slice.

## Included behavior

- Top-level `--export-stls DIR` with all-STL inputs exports the arranged
  placement (default/auto/forced arrange), whole-file byte-compared
  against Native in both lanes (official and seeded), into the given
  directory.
- `--convert-unit` on the plural arranged route converts per input
  before arranging.
- `--orient 1` (and `--orient 2` as the upstream no-op) on the plural
  arranged route matches Native bytes.

## Deferred behavior

- Plural inputs that are not all STL (mixed STL+3MF, plain 3MF, OBJ):
  unchanged today — they stay on the raw `export_stls` core route,
  which exports raw placement at exit 0. Native arranges merged
  models; parity for these needs non-STL arranged loaders.
- `--orient` with `--arrange 0` (singular or plural): Native orients
  on the raw route; the raw Ares route has no placement loader, stays
  refused.
- Plural `--convert-unit` with `--arrange 0`: raw per-input conversion
  is deferred; stays refused.
- Slice-subcommand `--export-stl(s)` arrange/orient/convert: separate
  adapter path, unchanged.

## Fixtures

Witnesses reuse the synthetic boxes generated in-test by the
`export_stl` test module (default-placement fixtures) beside the
existing plural multi-input tests. Native outputs are produced at run
time only; no Native bytes are committed.
