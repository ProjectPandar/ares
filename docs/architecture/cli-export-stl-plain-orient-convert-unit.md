# `--orient 1` with `--convert-unit` on plain 3MF, raw `--export-stl` route

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/OrcaSlicer.cpp::run`:

- `:4961-4972` the `convert_unit` transform: for every model,
  meters first (`looks_like_saved_in_meters` ->
  `convert_from_meters(true)`), else imperial
  (`looks_like_imperial_units` -> `convert_from_imperial_units(true)`).
  It runs in argv order before orient executes, with no
  input-format condition.
- `:4973-5002` the `orient` transform: 0 inserts requirement
  `false`, 1 inserts `true`, any other value leaves the map
  untouched.
- `:5051-5066` the `arrange` transform: 0 -> `need_arrange =
  false` (`:5057`). On the raw route the arrange block is
  skipped; export still runs.
- `:5268-5288` the requirement executes for every object
  (`orientation::orient(o)` at `:5278`) before the arrange block
  and with no `need_arrange` condition.
- `:6398-6412` the `export_stl` / `export_stls` actions call
  `export_models(IO::STL[, dir])`.

`src/libslic3r/Model.cpp`:

- `:976` `volume_threshold_inches = 8.0`; `:978-1000`
  `looks_like_imperial_units`; `:1003-1013`
  `convert_from_imperial_units` scales only sub-threshold objects.
- `:1016` `volume_threshold_meters = 0.008`; `:1018-1028`
  `looks_like_saved_in_meters`; `:1030-1041`
  `convert_from_meters`.
- `:1991-1998` `scale_mesh_after_creation`: scales volume
  geometry and volume offsets, not instance offsets.
- `:1883-1894` `center_around_origin`, `:1896-1921`
  `ensure_on_bed`, `:1967-1979` `ModelObject::rotate`.
  `Orient.cpp:625-636` `orientation::orient` composes score ->
  rotate -> `ensure_on_bed`.

Plain 3MF loads through the same `load_bbs_3mf` path; its
post-assemble correction (`Format/bbs_3mf.cpp:2337-2358`) moves
a single volume's world offset into the instance offset and
zeroes the volume offset (`v->set_offset(Vec3d::Zero())`,
`:2355`). Conversion therefore scales the plain geometry while
the instance offset (bbox center + build-item translation)
stays unscaled, and orient then rotates the scaled volume,
recenters on the rotated bounds, and grounds z through the
instance. Measured Native keys (asymmetric tetrahedron,
premise evidence): inch tetra oriented+converted
34.697^2x14.665 @ [-16.749,-16.649,0] (unscaled center (0.6,0.7)
minus rotated scaled bounds); a build item translated (3,4,0)
shifts the result by exactly (3,4); a multi-object file keeps
the per-object sub-threshold gate (the 20^3 partner stays
unscaled); `--orient 2` + convert already byte-matches the
convert-only result.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct`:
  `plain_raw_convert` (base `:151-156`) drops its
  singular-only and `args.orient != Some(1)` conditions: on the
  raw route (`--arrange 0`) with no blocked input formats,
  `--convert-unit` is admitted for plain inputs singular and
  plural, composed with `--orient 1`. The arranged route and
  OBJ keep today's refusals.
- `crates/ares-core/src/project/export_stl.rs::export_models`:
  the plain orient arm (base `:263-271`) drops the
  `unit.is_some()` refusal and loads via
  `geometry::load(input, filename, unit)` with the per-input
  unit already inferred above (merged decision over all inputs,
  meters first, `:224-245`).
- `geometry::orientation_model` uses
  `ImportedStl::from_plain_model` (new, `stl_units.rs`): the
  plain geometry arrives already centered by the loader, and
  the `bbs_3mf.cpp:2337-2358` decomposition carries a zero
  volume offset with no second centering pass. The earlier
  `from_model` reuse re-centered the centered vertices, which
  is exact only for integer-centered fixtures.

## Included behavior

Witnesses are byte-compared against Native in both lanes
(official and seeded), including stderr, the complete file
inventory, and `report/result.json` modulo time fields. All
orient witnesses use the asymmetric generated tetrahedron
(`ard-auto-orientation-determinism.md` bars symmetric/tied
byte witnesses):

- Singular `--orient 1 --convert-unit --arrange 0` on an inch
  plain tetrahedron (volume 0.167 < 8).
- Singular `--orient 1 --convert-unit --arrange 0` on a meter
  plain tetrahedron (volume 0.00167 < 0.008; meters mode).
- Singular `--orient 1 --convert-unit --arrange 0` on the inch
  tetrahedron with a translated (3,4,0) build item (unscaled
  instance-offset discriminator).
- Singular `--orient 1 --convert-unit --arrange 0` on a
  multi-object inch plain file (per-object gate with orient).
- Plural `--export-stls --orient 1 --convert-unit --arrange 0`
  inch plain tetrahedron + STL cube10 (merged per-input gate).
- Singular `--orient 1 --convert-unit --arrange 0` on an STL
  inch tetrahedron (already-accepted route; byte witness for
  the composition fix below).
- Controls: plain orient-only, plain convert-only,
  `--orient 2` + convert (all already byte-equal at base).

At base the pick cases fail in Ares with exit 254
(`unsupported STL export option --convert-unit`) while Native
exits 0, and the STL inch-tetra orient+convert control exits 0
on both sides with ULP-differing bytes.

## Signed-zero / ULP composition defect (fixed in this slice)

The STL inch-tetra orient+convert control differs from Native
by ~1e-6 (a few binary32 ULPs; rounded bounds read `-0.0` vs
`0.0`). It is the same composition family the plain route
takes, so it is fixed here and the control becomes a byte
witness:

- Scoring mesh: Ares `object_mesh`
  (`plater/auto_orient/project.rs`) transforms vertices with
  `transform_point_f32` (binary32 coefficients and arithmetic),
  while upstream scores `obj->mesh()` through `its_transform`
  (`deps_src/admesh/stl.h:362-366`), a double transform with
  one binary32 cast per vertex. The scoring direction differs
  by ULPs and so does the rotation. `object_mesh` now
  transforms in double and casts binary32 per step.
- Plain double-centering (above): the plain orientation model
  re-centered already-centered geometry via `from_model`,
  exact only when the center is an exact binary32 value
  (millimetre integer tetrahedron), off by ~1 ULP otherwise.
  The millimetre plain orient control regressed under a
  bounds-only rounding change during investigation; that
  change is not in this slice. Bounds in
  `rotate_volumes_and_recenter` / ensure-on-bed stay in double.

Both fixes are required for the inch/meter plain witnesses to
byte-match; neither touches the arranged route's placement
(controls stay green).

## OBJ refusal test removal

`cli_top_level_export_stl_obj_input_is_refused_as_deferred`
(`export_stl.rs:142-200` at base) runs Native (exit 0, writes
the STL) and then asserts Ares exits 254 `.obj: deferred`.
That pins Ares refusing what Native accepts, which the rules
forbid: an unported format is deferred behavior, not a pinned
state. The whole test is removed in its own `test(cli)` commit
at the start of this slice (it asserts nothing about Ares
parity). OBJ is listed under Deferred.

## Deferred behavior

- `--convert-unit` with plain inputs on the arranged route
  (singular and plural, with or without orient): upstream
  arrangement keeps the unscaled plain instance z (measured
  meter cube 100^3 @ [78,78,-49.95], imperial 25.4^3 @
  [115.3,115.3,-12.2]). Needs a plain placement model whose
  instance z survives arrangement; the core gate
  (`export_stl.rs:141`) and the CLI convert guard keep it
  refused.
- OBJ inputs everywhere (no parser in either loader; upstream
  `Format/OBJ.cpp` + `objparser.cpp` via `Model.cpp:357-360`),
  STEP and other dispatched formats.
- Cut objects remain unreachable on this route: the plain
  subset rejects slicer project metadata, the only source of
  `cut_id` on a plain load (`bbs_3mf.cpp:2322-2333`;
  `Model.cpp:985-995` `is_cut` condition).
- Slice-subcommand `--export-stl(s)` export flags (separate
  adapter path), unchanged.

## Scope limits

Top-level `--export-stl` (singular) and `--export-stls`
(plural) on plain metadata-free 3MF inputs (the
`check_plain_xml` subset) and STL inputs, raw route only
(`--arrange 0`), `--orient 1` / `--orient 2` composed with
`--convert-unit`. Everything in Deferred stays refused loudly
where it is refused today.

## Fixtures

All plain inputs are generated in-test in the minimal plain
3MF form of the existing plain witnesses (tetrahedron
points/faces of the existing synthetic inputs, scaled x0.1 /
x0.01 in binary32 for the inch/meter cases, translated and
multi-object variants likewise). The STL partners are
generated in-test. Native outputs are produced at run time
only; no Native bytes are committed.
