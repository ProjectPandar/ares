# `--orient` with plain 3MF on the arranged `--export-stl` route

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/OrcaSlicer.cpp::run`:

- `:4973-5002` the `orient` transform: option 0 inserts requirement
  `false` from `:4983`, 1 inserts `true` from `:4994`, any other value
  leaves the requirement map untouched. No input-format condition.
- `:5051-5066` the `arrange` transform: 0 -> `need_arrange = false`
  (`:5057`), 1 -> `true` (`:5061`), other values leave it unchanged.
- `:5268-5288` the orient requirement executes for every object of
  every model (`orientation::orient(o)` at `:5278`) before the
  arrange block (`:5346`; the CLI branch at `:5619`), with no
  `need_arrange` condition.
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
(`Format/bbs_3mf.cpp:2337-2358`) moves a single volume's offset into
the instance offset and zeroes the volume offset. On the raw route
that decomposition is observable (measured plain raw tower orient
`[0,-55,0]` vs STL raw `[-5,-60,0]`): the instance keeps the
footprint center. On the arranged route arrangement recomputes
instance x/y from bed geometry and orient grounds z, so the loaded
decomposition is overwritten — measured arranged plain orient lands
where arranged STL orient lands for the same geometry, and a
translated build item exports at the untranslated position.

That overwrite is only up to translation. The loaded decomposition
also determines the geometry fed to the orienter: plain volumes
are centered once (`ModelVolume::center_geometry_after_creation`,
`Model.cpp:2793-2810`; `_generate_volumes_new` adds them with the
default `modify_to_center_geometry = true`, `bbs_3mf.cpp:5346`
with `Model.hpp:445`), and the correction loop above then leaves
an identity volume transform over that once-centered mesh. The
scoring mesh is `ModelObject::mesh()` (`Model.cpp:1675-1701`:
volume matrix, then instance matrix, each applied with
`its_transform`, `deps_src/admesh/stl.h:362-366` — double
arithmetic, one binary32 cast per vertex). A second centering of
a plain volume has no upstream counterpart, and at sub-millimetre
scale it is observable in binary32: restoring the centered
vertices by the bbox center and re-centering moves coordinates by
1 ULP and changes the winning face normal (measured in the
fixtures section), while at millimetre scale the round trip is
exact.

The lay-down direction of a symmetric box is a ranking tie in
`AutoOrienter` (the two end-over rotations have equal
unprintability), and `docs/architecture/ard-auto-orientation-
determinism.md` records the tie handling: first-insertion order
with stable ranking, with upstream's `unordered_map` traversal and
`std::sort` ordering treated as library implementation details,
not semantics. That ARD bars Native-equality assertions
on symmetric/tied meshes and requires complete-output witnesses to
use asymmetric meshes with no ranking or selection tie. The
orientation witnesses below therefore use the scalene tetrahedron
already used by this test module's synthetic inputs (its slanted
face is the unique largest face, so the winning orientation has no
tie), not a symmetric tower box.

The same ARD governs the meter-scale tetrahedron: at that scale
every candidate extent is below the absolute `FIRST_LAY_H`
thresholds (`Orient.cpp:412-414`, `Orient.hpp:70`), so the cost
components collapse to direction-independent constants and seven
candidates share the bitwise minimum. Upstream stores results in
an `unordered_map` (`Orient.cpp:153`) and sorts by cost only
(`:175`), so the Native winner among ties is traversal order;
the ARD forbids reproducing it. No witness asserts Native
equality at meter scale.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct`: the orient
  refusal (base `:157-160`, `orient != 0 && !all_stl`) gains
  `&& !arrange_default`. On the arranged route (`arrange_default` at
  base `:150`: not `--arrange 0`, every input STL or plain 3MF)
  plain inputs are admitted; the raw arm keeps refusing plain
  orient, and OBJ stays refused because `arrange_default` is false
  for it. `ExportRequest.orient` already threads
  `args.orient == Some(1)` (base `:184`), so `--orient 2` admits on
  the arranged route with orientation off, matching upstream's
  untouched requirement map.
- No core change: `export_stls_arranged_inner`
  (`crates/ares-core/src/project/export_stl.rs:82`) already builds
  plain placement models (`geometry::arranged_model`, `:144`),
  carries `orient` into the arranged request (`:159-160`,
  `Placement::Arrange`), and composes volume-under-instance
  vertices (`:188`) when orient is set — the path the accepted STL
  arranged-orient slices exercise.
- Sub-millimetre follow-up (this amendment): the
  `oriented_vertices` composition assumes the plain
  decomposition (centered volume geometry under the loader's
  volume transform, cf. `geometry::orientation_model`), but for
  orient without conversion the arranged loader instead builds
  the placement model STL-style (`geometry::arranged_model`:
  restored vertices re-centered by `stl_model_volume`).
  `export_stls_arranged_inner` therefore builds plain placement
  models through `geometry::orientation_model` when `orient` is
  set and keeps `geometry::arranged_model` otherwise (whose
  unit-converted branch already delegates to
  `orientation_model`). One site; the scorer
  (`object_mesh`, double transform with one binary32 cast per
  `its_transform`) is unchanged.
- Non-orient sub-millimetre follow-up (this amendment): the
  same restored pairing without orientation is still wrong for
  plain loads, because the plain decomposition is not
  scale-dependent. Upstream centers plain volume geometry once
  (`Model.cpp:2793-2810`), zeroes the volume offset and moves
  the world offset to the instance (`bbs_3mf.cpp:2337-2358`),
  grounds the instance at load (`OrcaSlicer.cpp:1978`,
  `Model.cpp:1896-1921`), and arrangement preserves the instance
  z (`Model.hpp:1531-1538` writes x/y only). The exported vertex
  is therefore the once-centered binary32 vertex under the
  arranged instance (`Model.cpp:1675-1695`, `:3184-3187`;
  `its_transform`, `deps_src/admesh/stl.h:362-366`).
  `export_stls_arranged_inner` therefore builds every plain
  placement model through `geometry::orientation_model`
  (centered vertices, identity volume, instance carrying
  center + build-item offset) and exports every plain mesh
  with `oriented_vertices`, regardless of orientation or unit
  conversion. Each mesh records its load origin where that
  decomposition happens (`geometry::plain` sets the
  from-plain-3MF flag; STL meshes keep the STL import origin),
  which selects the export composition. STL meshes keep the
  restored pairing, which is upstream's decomposition for STL
  imports. At millimetre scale with exactly representable
  centers (integer fixtures, the 0.5 inch-cube center) the two
  plain compositions are arithmetically identical; witnesses
  below pin that.

## Included behavior

Witnesses are byte-compared against Native in both lanes (official
and seeded), including stderr, the complete file inventory, and
`report/result.json` modulo time fields:

- Singular `--orient 1` on a generated plain tetrahedron
  (the `POINT`/`FACE` geometry of `synthetic_stl` in
  `export_stl.rs`, slanted face down, unique winner), with
  `--arrange` omitted and with `--arrange 1` (byte-identical in
  Native), and with a translated build item (30,40,0 -> same
  arranged oriented position as untranslated).
- Singular `--orient 1` on the tracked plain single-object file
  (`plain.3mf`, object `cube`) and on the tracked plain
  multi-object file (`alpha`/`beta` -> arranged order beta,
  alpha).
- Singular `--orient 2` on a generated plain tower (upright
  arranged export; requirement untouched upstream, no scoring).
- Plural `--export-stls` plain tetrahedron + STL cube with
  `--orient 1` (arranged order cube, tetrahedron).
- Singular `--orient 1` on the generated plain tetrahedron
  scaled to 0.1 (extent 1, slanted face down, unique winner) and
  on a generated multi-object plain file whose first object is
  that tetrahedron (arranged order partner, tetrahedron),
  byte-compared as above. At the pre-amendment base both exit 0
  on both sides and differ only in oriented z coordinates
  (max 8.4e-8); the millimetre and STL controls for the same
  geometry are byte-equal there.
- Singular arranged export without orientation or conversion
  on generated plain tetrahedra scaled to 0.1 (inch) and 0.01
  (meter), single-object and multi-object (arranged order
  partner, sub-mm tetrahedron), and plural with an STL cube
  partner, byte-compared as above. At the pre-amendment base
  both exit 0 on both sides; the inch cases differ only in
  grounded z (1.49e-8) and the meter cases by 1 ULP in arranged
  x (7.63e-6 at ~128) plus derived normals.
- Controls on the same arranged route without orientation:
  the millimetre tetrahedron, the inch cube (exact 0.5
  center), and the meter cube — byte-equal before this
  amendment and required to stay byte-equal.

At base these fail in Ares with exit 254
(`unsupported STL export option --orient`) while Native exits 0.
No witnesses assert refusals: arms Native accepts but Ares does not
yet port are deferred behavior, not pinned states.

## Deferred behavior

- `--orient` with plain inputs on the raw route (`--arrange 0`,
  singular and plural): needs plain-decomposition orientation
  models in the raw orient branch (`export_stl.rs:245-251` core
  gate, `:253-262` STL-only branch) per the
  `bbs_3mf.cpp:2337-2358` correction; measured raw tower
  `[0,-55,0]`, cube `[0,0,0]`.
- `--convert-unit` with plain inputs on the arranged route:
  upstream converts at `OrcaSlicer.cpp:4961-4972`
  (`Model.cpp:978-1041`) and `scale_mesh_after_creation`
  (`Model.cpp:1991-1998`) scales geometry and volume offsets while
  the plain instance center stays unscaled; composed with
  arrangement this measures a meter 0.1^3 cube at
  `[78,78,-49.95]` and an imperial 1^3 cube at
  `[115.3,115.3,-12.2]` (z ungrounded). The core gate
  (`export_stl.rs:139-143`) and the CLI convert guard keep it
  refused; the raw singular plain convert route (already ported)
  is unchanged. Plural/multi-input plain convert and any
  orient+convert plain combination stay refused as today.
- `--orient` without conversion at meter scale (extent below
  the absolute `FIRST_LAY_H` thresholds), on the arranged route:
  seven candidates tie bitwise and Native's winner is
  `unordered_map` traversal order (`Orient.cpp:153,175`), which
  `ard-auto-orientation-determinism.md` excludes from
  reproduction. No witness asserts equality there.
- OBJ inputs everywhere (no parser in either loader; upstream
  `Format/OBJ.cpp:38-242` via `Model.cpp:357-360`), STEP and other
  dispatched formats.
- Cut objects remain unreachable on this route: the plain subset
  rejects slicer-pe project metadata, which is the only source of
  `cut_id` on a plain load (`bbs_3mf.cpp:2322-2333`).
- Slice-subcommand `--export-stl(s)` export flags (separate
  adapter path), unchanged.

## Scope limits

Top-level `--export-stl` (singular) and `--export-stls` (plural)
on plain metadata-free 3MF inputs (the `check_plain_xml` subset)
mixed with STL inputs, arranged route only (omitted/auto/forced
arrange), `--orient 1` and `--orient 2`. Everything in Deferred
stays refused loudly where it is refused today.

## Fixtures

Tracked inputs under `tests/parity/export-stl-plain-raw/`
(`plain.3mf`, `multi.3mf`), included with `include_bytes!` at test
time; tetrahedron (and translated variant) and tower plain files
are generated in-test in the same minimal plain 3MF form as the
existing plain witnesses (the singular cube STL partner is
generated in-test as on the arranged plain route). Native outputs
are produced at run time only; no Native bytes are committed.

The 0.1-scale inputs are likewise generated in-test (the existing
`plain_tetra_3mf` generator scaled by 0.1, and a generated
two-object file pairing that tetrahedron with a 20-cube partner).
The non-orient sub-millimetre inputs use the same generators
scaled by 0.1 and by 0.01 (single-object, multi-object with the
20-cube partner, and plural with a generated STL cube partner),
plus millimetre tetrahedron and inch/meter cube controls.
Plain 3MF is third-party input: Native has no CLI writer for it
(`export_models` has no plain 3MF case, `OrcaSlicer.cpp:8370`),
and its only reachable 3MF writer (`--export-3mf`,
`export_project` at `:8081`) emits a BBS project archive, not the
plain subset this route accepts. Native therefore runs on the
same generated bytes as Ares at test time.
