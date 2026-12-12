# `--orient` with plain 3MF on the raw `--export-stl` route

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/OrcaSlicer.cpp::run`:

- `:4973-5002` the `orient` transform: option 0 inserts requirement
  `false`, 1 inserts `true` (`:4994`), any other value leaves the
  requirement map untouched. No input-format condition.
- `:5051-5066` the `arrange` transform: 0 -> `need_arrange = false`
  (`:5057`), 1 -> `true` (`:5061`), other values leave it unchanged.
  On the raw route (`--arrange 0`) the arrange block is skipped;
  export actions still run.
- `:5268-5288` the orient requirement executes for every object of
  every model (`orientation::orient(o)` at `:5278`) before the
  arrange block and with no `need_arrange` condition: orient is
  not arranged-route-only upstream.
- `:6398-6412` the `export_stl` / `export_stls` actions call
  `export_models(IO::STL[, dir])`; `:8332-8366` writes one binary
  STL per model object.

`src/libslic3r/Orient.cpp:625-636` `orientation::orient` scores the
object mesh with `AutoOrienter`, rotates the volumes
(`ModelObject::rotate`, `src/libslic3r/Model.cpp:1967-1979`),
recenters on the rotated raw bounds (`center_around_origin`,
`:1883-1894`), and grounds the instances (`ensure_on_bed`,
`:1896-1921`).

Plain 3MF loads through the same `load_bbs_3mf` path as every 3MF
(`Model.cpp:467-472`). Its post-assemble correction
(`Format/bbs_3mf.cpp:2337-2358`) moves a single volume's offset
into the instance offset and zeroes the volume offset
(`v->set_offset(Vec3d::Zero())`, `:2355`). On the raw route that
decomposition is observable: the oriented plain result keeps the
bbox-center footprint in x/y where the STL result is centered on
the origin (measured: plain tetra orient raw min `[-0.83,0.17]`
vs STL tetra `[-6.83,-6.83]`, diff exactly the tetra bbox center
`(6,7)`; a build item translated `(30,40,0)` shifts the result by
exactly `(30,40)`). On the arranged route arrangement recomputes
instance x/y and orient grounds z, so the decomposition is
overwritten — which is why the accepted arranged plain orient
slice needed no decomposition model. The raw route does.

The lay-down direction of a symmetric box is a ranking tie in
`AutoOrienter`, and `docs/architecture/ard-auto-orientation-
determinism.md` bars Native-equality assertions on symmetric/tied
meshes: witnesses therefore use only asymmetric meshes (the
scalene tetrahedron of the existing synthetic inputs, whose
slanted face is the unique largest face), never a tower
orient-1 byte witness.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct`: the orient
  refusal (base `:158`, `orient != 0 && !all_stl &&
  !arrange_default`) is re-keyed to `!all_stl_or_plain` (already
  computed at `:147-149`), admitting plain inputs on the raw arm;
  OBJ stays refused (plural by this clause, singular by the
  earlier `.obj: deferred` guard). `plain_raw_convert`
  (`:151-152`) gains `args.orient != Some(1)` so the
  orient+convert plain combination below stays refused.
  `ExportRequest.orient` already threads `args.orient ==
  Some(1)` (`:184`), so `--orient 2` admits on the raw route
  with orientation off, matching upstream's untouched
  requirement map.
- `crates/ares-core/src/project/export_stl.rs::export_models`:
  the orient gate (`:246-251`, "STL export orientation requires
  STL input") and the STL-only orient branch (`:253-262`) gain
  a plain arm: admit `.3mf`, refuse any converted unit loudly
  (see Deferred), load once via `geometry::load` and feed
  each mesh to the export list and to a new
  `geometry::orientation_model` helper. The STL arm is
  unchanged, as are the non-orient arms.
- `geometry::orientation_model` (beside `arranged_model`,
  `geometry.rs:167`): builds a `crate::Model` from the mesh's
  already-centered vertices (not the restored raw vertices
  `arranged_model` uses) and calls `ImportedStl::from_model`;
  `stl_model_volume` re-centers that model and sets the volume
  transform to its bbox center (≈ identity for centered
  vertices), i.e. the zero volume offset of the
  `bbs_3mf.cpp:2337-2358` correction. It then applies the one
  new `ImportedStl` setter, `with_plain_instance_offset`:
  instance translation = mesh `center + offset` (`geometry.rs:21-22`
  — bbox center plus the build-item translation with the plain
  loader's z grounding adjustment), the instance half of the
  same correction. The setter is set only by this helper, so
  the STL import default (`from_volume` grounding) and the
  arranged paths keep byte-identical output.
- No other core change: scoring, rotation, recentering, and
  grounding reuse `Project::from_cli_stl_models` +
  `apply_cli_orientation` and `mesh.oriented_vertices`
  (volume-under-instance), as on the accepted raw STL orient
  and arranged plain orient routes.

## Included behavior

Witnesses are byte-compared against Native in both lanes
(official and seeded), including stderr, the complete file
inventory, and `report/result.json` modulo time fields. All
plain witnesses use asymmetric generated tetrahedra:

- Singular `--orient 1 --arrange 0` on a generated plain
  tetrahedron.
- Singular `--orient 1 --arrange 0` on the same tetrahedron
  with a translated build item (30,40,0 — the decomposition
  discriminator).
- Singular `--orient 2 --arrange 0` on the plain tetrahedron
  (requirement untouched upstream; raw export, no scoring).
- Singular `--orient 1 --arrange 0` on a generated
  multi-object plain file (two named tetrahedra, build order).
- Plural `--export-stls --orient 1 --arrange 0` plain
  tetrahedron + STL cube.
- Plural `--export-stls --orient 1 --arrange 0` multi-object
  plain + STL cube.

At base these fail in Ares with exit 254
(`unsupported STL export option --orient`) while Native
exits 0. No witnesses assert refusals: arms Native accepts
but Ares does not yet port are deferred behavior, not
pinned states.

## Deferred behavior

- `--orient`+`--convert-unit` with plain inputs on the raw
  route: upstream converts at `OrcaSlicer.cpp:4961-4972`
  before orient executes, scaling the volume geometry while
  the plain instance offset (bbox center + translation)
  stays unscaled (measured inch cube: 25.4^3 @
  `[-12.2,-12.2,0]`). The core plain orient arm refuses a
  converted unit and the CLI `plain_raw_convert` clause
  refuses the combination first: a loud deferral with this
  reason, kept refused in this slice; no witness asserts it.
- `--convert-unit` with plain inputs on the arranged route:
  upstream converts before arrange and the arrangement
  keeps the unscaled plain instance z (measured meter
  0.1^3 cube at `[78,78,-49.95]`, imperial 1^3 at
  `[115.3,115.3,-12.2]`, z ungrounded, translation-invariant).
  Needs a plain placement model whose instance z survives
  arrangement; the core gate (`export_stl.rs:139-143`) and
  the CLI convert guard keep it refused. The raw singular
  plain convert route (already ported) is unchanged.
- OBJ inputs everywhere (no parser in either loader;
  upstream `Format/OBJ.cpp:38-242` via `Model.cpp:357-360`),
  STEP and other dispatched formats.
- Cut objects remain unreachable on this route: the plain
  subset rejects slicer-pe project metadata, which is the
  only source of `cut_id` on a plain load
  (`bbs_3mf.cpp:2322-2333`).
- Slice-subcommand `--export-stl(s)` export flags (separate
  adapter path), unchanged.

## Scope limits

Top-level `--export-stl` (singular) and `--export-stls`
(plural) on plain metadata-free 3MF inputs (the
`check_plain_xml` subset) mixed with STL inputs, raw route
only (`--arrange 0`; arranged plain orient is already
accepted), `--orient 1` and `--orient 2`, without
`--convert-unit`. Everything in Deferred stays refused
loudly where it is refused today.

## Fixtures

All plain inputs are generated in-test in the minimal plain
3MF form of the existing plain witnesses (tetrahedron
points/faces of `export_stl.rs` synthetic inputs; the
multi-object and translated variants likewise). The STL
plural partner is generated in-test. Native outputs are
produced at run time only; no Native bytes are committed.
