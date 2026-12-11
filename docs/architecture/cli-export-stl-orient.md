# Top-level `--export-stl` `--orient 1` (singular, arranged route)

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/OrcaSlicer.cpp::run`:

- `:4973-5002`: the `orient` transform reads the `orient` config option:
  `0` inserts a requirement of `false` for every loaded object (`:4983`),
  `1` inserts `true` (`:4994`), and any other value leaves the
  requirement map untouched.
- `:5270-5288`: the requirement is executed before the arrange block:
  objects whose requirement is set are passed to
  `orientation::orient(o)` (`:5275-5279`), which scores the object mesh
  with `AutoOrienter`, calls `obj->rotate(angle, axis)`, and ensures the
  object on the bed (`src/libslic3r/Orient.cpp:625-636`).
  `ModelObject::rotate` (`src/libslic3r/Model.cpp:1883-1894`) rotates the
  volumes and recenters them on the rotated raw bounds; instances are
  not rotated. The execution runs whether or not arrange is armed.
- `:5343-5346`: `oriented_or_arranged |= need_arrange`; the models are
  then arranged (`:5619` global-arrange branch) before any action runs.
  For STL inputs `need_arrange` starts armed (`:1545`, `:1926`), so on
  the arranged route orientation is applied to the upright model first
  and arrangement packs the oriented bounds.
- `:6398-6404` (`export_stl` action) then `CLI::export_models`
  (`OrcaSlicer.cpp:8349-8365`): per object `store_stl(path, model_object, true)`
  at `:8358`, writing the volume-and-instance-transformed mesh.

Other values (parsed as `2`) never insert a requirement, and the map
lookup at `:5275` defaults to `false` for STL loads, so `--orient 2` is
observably identical to `--orient 0`: measured byte-equal on upright and
already-lying fixtures in both lanes. `--orient 1` on a tall tower lays
it down (10x10x120 becomes 10x120x10) before arrangement.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct` (top-level route):
  the orient refusal applies unless the singular arranged route is in
  use without unit conversion. `ExportRequest` carries
  `orient: bool` (`args.orient == Some(1)`; the slice-subcommand route
  passes `false` and keeps its own refusal). `--orient 2` threads
  `false`, matching the upstream no-op.
- `crates/ares-core/src/project/export_stl.rs`:
  `export_stls_arranged` and `export_stls_arranged_with_unit_conversion`
  take an `orient` flag into `export_stls_arranged_inner`. The placement
  request no longer hardcodes `orient: false`: the loader applies
  `apply_cli_orientation` (existing slice-route scoring and volume
  rotation in `plater/auto_orient/project.rs`), then arranges the
  oriented bounds.
- The placement loader returns instance transforms only, while
  orientation rotates volumes. The arranged inner therefore also reads
  each oriented object's volume transform from a scoring project built
  from the same imported models (same `apply_cli_orientation` path) and
  folds it into the matrix baked into the export mesh, so the exported
  vertices carry volume rotation, recentering, and instance placement
  exactly once and in the upstream order.

## Included behavior

- Single-input top-level `--export-stl --orient 1` on a tall box exports
  the laid-down arranged placement, byte-compared against Native in both
  lanes (official and seeded).
- `--orient 1` combined with `--arrange 1` (forced) and with a second
  input matches Native likewise; orientation is scored per object.
- `--orient 2` on upright and lying boxes matches the `--orient 0`
  Native bytes in both lanes; `--orient 0` control unchanged.
- Omitted-arrange, auto-arrange, forced-arrange, convert-unit, and
  rotation witnesses keep passing unchanged.

## Deferred behavior

- `--orient 1` with `--arrange 0`: Native still orients (execution at
  `:5270-5288` is independent of `need_arrange`), but the raw Ares route
  has no placement loader to score against; orienting there is separate
  wiring and stays refused here.
- Plural `--export-stls` with `--orient`: the Ares plural route exports
  raw placements while Native arranges, so plural orientation parity is
  blocked on the plural arrangement decision.
- `--orient 1` combined with `--convert-unit`: conversion runs before
  orientation upstream (`:4961-4972`), but the combination needs its own
  scaled-input witness and stays refused here.
- Slice-subcommand `--orient`: separate adapter path, unchanged.
- Plural/multi-input/raw `--convert-unit` and non-STL inputs (OBJ, 3MF,
  STEP) on the arranged route: separate slices with their own transform
  and loader boundaries.

## Fixtures

Orient witnesses use synthetic box STLs generated in-test by the
`export_stl` test module (tall 10x10x120 and lying 10x120x10 boxes) plus
the existing tetra inputs. Native outputs are produced at run time only;
no Native bytes are committed.
