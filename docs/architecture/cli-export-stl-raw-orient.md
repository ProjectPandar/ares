# Top-level raw-route `--orient` (`--arrange 0`, STL inputs)

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp::run`:

- `:4961-4972`: the `convert_unit` transform runs first over the
  merged model (`:4040-4055`).
- `:4973-5002`: the `orient` transform reads the `orient` config
  option: `0` inserts a requirement of `false` for every loaded
  object (`:4983`), `1` inserts `true` (`:4994`), and any other
  value leaves the requirement map untouched.
- `:5051-5066`: the `arrange` transform: `0` clears `need_arrange`
  (`:5057`), so the export keeps the raw imported placement.
- `:5268-5290`: the orient requirement executes for every object of
  every model before the arrange block, with no `need_arrange`
  condition: objects whose requirement is set go through
  `orientation::orient(o)` (`:5275-5279`). Orienting therefore
  happens on the raw route exactly as on the arranged route.
- `:6398-6412`: the `export_stl` and `export_stls` actions differ
  only in the output directory; both call
  `export_models(IO::STL[, dir])` after transforms, orient, and
  arrange.

`src/libslic3r/Orient.cpp:625-636` `orientation::orient(ModelObject*)`:
scores `obj->mesh()` with `AutoOrienter`, rotates the volume
transforms to the selected direction (`ModelObject::rotate`,
`src/libslic3r/Model.cpp:1967-1979`), recenters on the rotated raw
bounds (`center_around_origin`, `Model.cpp:1883-1894`), and grounds
the instances (`ensure_on_bed`, `Model.cpp:1896-1921`). Instances
are not rotated.

Measured raw coordinates confirm the composition: a 10x10x120 tower
with `--orient 1 --arrange 0` exports 10x120x10 at [-5,-60,0] —
rotated bounds recentered on the origin in x/y, grounded in z, with
no restore of the original corner placement. A symmetric cube
exports recentered at [-5,-5,0]. `--orient 2` leaves the map
untouched, so the requirement defaults to false and the export is
byte-equal to raw upright.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct`: the orient
  refusal (`args.orient != 0 && !arrange_default`) narrows so raw
  STL inputs are admitted; `ExportRequest.orient` is already
  `args.orient == Some(1)`, so `--orient 2` threads `false`.
- `crates/ares-core/src/project/export_stl.rs`: the existing raw
  entry points take `orient` as a parameter alongside the unit
  option — `export_stls(inputs, repair, orient)` and the
  unit-conversion entry's internal fold — rather than new
  per-combination siblings. `export_models` gains the same
  parameter. When orient is set, each loaded mesh (after unit
  conversion) is scored with the existing `auto_orient_mesh`, its
  volume matrix is built by the same rotate-and-recenter path the
  slice loader applies (`apply_cli_orientation` on a project built
  from the same imported STL models), and the vertices are written
  through the arranged route's `Mesh::oriented_vertices`
  composition with the instance matrix replaced by the raw
  placement the unoriented route restores (exact center restore
  plus bed grounding). No new scoring code.

## Included behavior

- Top-level `--export-stl --orient 1 --arrange 0` on a tall STL box
  exports the laid-down, recentered raw placement, byte-compared
  against Native in both lanes (official and seeded); the symmetric
  cube case pins the recentering.
- Multi-input singular and plural `--export-stls DIR` with the same
  flags export the same bytes by basename.
- `--orient 1 --arrange 0 --convert-unit` on an imperial-scale
  tower converts first, then lays down, matching Native.
- `--orient 2 --arrange 0` is byte-equal to the raw upright export;
  `--orient 0` and plain `--arrange 0` controls are unchanged.
- Arranged-route orient witnesses keep passing unchanged.

## Deferred behavior

- Non-STL inputs on singular/plural routes (OBJ, plain/BBL 3MF,
  STEP): OBJ needs a loader in both export loaders; plain 3MF raw
  contents already match Native (only the export filename stem
  differs); plural non-STL default arrangement needs non-STL
  arranged loaders.
- Multi-shell STL files: upstream thresholds are per object; Ares
  infers from the whole-file solid volume, as on every accepted
  conversion route.
- Slice-subcommand `--export-stl(s)` orient (separate adapter
  path, `export_stl.rs:30-80` area), unchanged.

## Fixtures

Witnesses generate synthetic single-solid STL boxes in-test
(millimetre cube10, tall tower, imperial tower) beside the existing
`export_stl` tests. Native outputs are produced at run time only;
no Native bytes are committed.
