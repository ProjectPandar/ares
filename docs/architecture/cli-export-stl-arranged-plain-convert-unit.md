# `--convert-unit` with plain 3MF on the arranged `--export-stl` route

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/OrcaSlicer.cpp::run`:

- `:1545` initializes `need_arrange = true`; `:1926` the
  non-BBL load branch sets it true (plain 3MF is not BBL);
  `:5051-5066` the `--arrange` transform: 0 -> `false`
  (`:5057`), 1 -> `true` (`:5061`), other values leave it
  untouched. The arrange block runs at `:5619`.
- `:4040-4055` merges every loaded model into one before the
  transforms, so unit conversion decides once over all objects.
- `:4961-4972` the `convert_unit` transform: meters first
  (`looks_like_saved_in_meters` -> `convert_from_meters(true)`),
  else imperial (`looks_like_imperial_units` ->
  `convert_from_imperial_units(true)`). It runs before the
  orient execution (`:5270-5288`, `orientation::orient(o)` at
  `:5278`) and before arrangement, with no input-format
  condition.
- `:1976-1978` the non-BBL load branch calls
  `o->ensure_on_bed()` per object while files load, i.e. with
  the **unscaled** extent, before the convert transform runs.
- `:6272-6281` the post-arrange `ensure_on_bed` block runs
  only when the `ensure_on_bed` config is true; its default
  is false (`src/libslic3r/PrintConfig.cpp:12946-12949`).
- `:6398-6412` the `export_stl` / `export_stls` actions call
  `model.add_default_instances()` (`Model.cpp:805-812`: only
  objects with no instance gain one) then
  `export_models(IO::STL[, dir])`; `:8332-8358` writes one
  binary STL per model object, `:8440-8467` naming
  `obj_<index>_<object name>.stl`.

Plain 3MF loads through `load_bbs_3mf`
(`src/libslic3r/Model.cpp:467-472`, the same loader for every
3MF). The exported vertex is `ModelObject::mesh()`
(`Model.cpp:1675-1684`): the raw mesh (volumes under their
volume transforms, `:1686-1695`) under each instance
transform (`ModelInstance::transform_mesh`, `:3184-3187`).

Each part of the arranged converted composition comes from a
distinct upstream step:

| part | upstream producer |
|---|---|
| centered scaled vertices | `_generate_volumes_new` flips negative-volume triangles then `object.add_volume(...)` (`Format/bbs_3mf.cpp:5343-5346`); `add_volume` centers the geometry (`Model.cpp:1389-1413` -> `center_geometry_after_creation`, `:2793-2810`, which also sets the volume offset to the bbox shift). Conversion then scales that centered mesh: `Model::convert_from_meters` / `convert_from_imperial_units` (`Model.cpp:1003-1013`, `:1030-1041`; thresholds `:976`, `:1016`, per-object sub-threshold only) call `ModelObject::scale_mesh_after_creation` (`:1991-1998`), whose `scale_geometry_after_creation` (`:3117-3124`) scales the mesh itself, so centered geometry stays centered at the new size. |
| zero volume offset | The post-assemble correction (`bbs_3mf.cpp:2337-2358`): when the composed volume world offset differs from the instance offset, every instance offset becomes the composed world offset (`:2353`) and the volume offset is zeroed (`v->set_offset(Vec3d::Zero())`, `:2355`). |
| unscaled instance offset | The same correction writes the world offset into the instance (`:2347-2353`). Conversion scales only the volume offset (`Model.cpp:1995`, `scale * v->get_offset()`), which is zero for plain loads, and scales no instance offset. The load-time `ensure_on_bed` (`OrcaSlicer.cpp:1976-1978`) grounds instance z with the unscaled extent before conversion. |
| preserved z through arrangement | `ModelInstance::apply_arrange_result` (`Model.hpp:1531-1538`) writes rotation and instance offsets x/y only; arrangement (`OrcaSlicer.cpp:5619`) therefore keeps the loaded instance z. The final grounding block is off by default (above). |
| export composition | `export_models` (`OrcaSlicer.cpp:8332-8358`) calls `store_stl(path, model_object, true)`; the bytes are `ModelObject::mesh()` under the arranged instance (`Model.cpp:1675-1684`, `:3184-3187`). |

Measured consequences, each following from the rows above:
a meter plain cube (file extent 0.1, loaded instance z 0.05)
converts to 100^3 and exports at z = 0.05 - 50 = -49.95 with
x/y at the arranged bed position; an imperial 1^3 cube
exports at z = 0.5 - 12.7 = -12.2; a build item translated
(3,4,5) exports byte-identical to the untranslated item
(arrangement overwrites x/y, and the z term is the loaded
instance z, independent of the item translation after the
correction and load-time grounding); `--orient 2` and forced
`--arrange 1` are byte-identical to the omitted forms (both
leave the relevant state untouched upstream). An STL cube of
the same file size exports grounded at z = 0 instead: its
volume offset (the bbox shift) is scaled by conversion
(`Model.cpp:1995`), unlike the plain zero volume offset.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct`: the
  convert-unit refusal (base `:171-172`,
  `args.convert_unit && !all_stl && !plain_raw_convert`) gains
  an arranged-arm admission: it does not fire when
  `arrange_default` holds (base `:150`: not `--arrange 0`,
  every input STL or plain 3MF). `--orient 1` rides the same
  arranged arm: the placement loader orients and grounds each
  placed object (`apply_cli_orientation` ->
  `apply_object_orientation`, rotating volumes and shifting
  instances by `-min_z`, mirroring `orientation::orient`
  `Orient.cpp:625-636` and `ensure_on_bed`
  `Model.cpp:1896-1921`), so no separate admission is needed.
  The raw arm (`plain_raw_convert`, base `:151`) is unchanged;
  OBJ inputs keep `arrange_default` false and stay refused.
- `crates/ares-core/src/project/export_stl.rs::
  export_stls_arranged_inner` (base `:83`): for a plain mesh
  the loader actually scaled (`geometry.rs:316-327` sets the
  mesh's converted marker per sub-threshold object), build
  the placement model from the plain decomposition instead
  of refusing (base `:140-144`): centered scaled vertices,
  zero volume offset, instance carrying the unscaled world
  offset — the construction `geometry::orientation_model`
  (base `geometry.rs:178-190`, via
  `ImportedStl::from_plain_model` +
  `with_plain_instance_offset`,
  `project/domain/stl_units.rs:90`, `:178`) already uses for
  the raw orient route. Unscaled plain meshes in the same
  input keep `geometry::arranged_model` (base
  `geometry.rs:167-170`); STL inputs keep
  `ImportedStl::read` + `convert_to_millimeters`.
- Exported vertices in the arranged pool loop (base
  `:188-192`): a converted plain mesh composes its centered
  vertices under the placement volume and instance matrices
  (the existing `oriented_vertices` composition,
  `geometry.rs:87-98`) instead of the center-restoring
  `arranged_vertices` (base `geometry.rs:71-80`), whose
  stored center is intentionally unscaled for plain meshes
  (raw-route rule). Arrangement preserves the instance z
  (`plater/arrange_job/finalize.rs:28-31` mirrors the
  x/y-only apply), so the unscaled instance z reaches the
  exported bytes. Every other mesh keeps today's
  composition, so accepted STL arranged conversion bytes are
  unchanged.
- No other core changes: unit inference over the merged
  model (`export_stl.rs:94-124`), plain loading and scaling
  (`geometry.rs:243`, `:316-327`), naming, and the raw
  routes are unchanged.

## Included behavior

Witnesses are byte-compared against Native in both lanes
(official and seeded), including stderr, the complete file
inventory, and `report/result.json` modulo time fields:

- Singular `--convert-unit` on a meter plain cube
  (0.1^3 -> 100^3 at z -49.95) and on an imperial plain cube
  (1^3 -> 25.4^3 at z -12.2), omitted, forced (`--arrange 1`)
  and `--orient 2` forms byte-identical in Native.
- Singular `--convert-unit` on an imperial plain tetrahedron
  (asymmetric geometry; z -12.2 from its loaded instance z).
- Singular `--convert-unit` on a meter plain cube whose build
  item is translated (3,4,5) (byte-identical to untranslated).
- Singular `--convert-unit` on a multi-object imperial plain
  file (converted tetrahedron at z -12.2 beside its unscaled
  20^3 partner grounded at z 0).
- Plural `--export-stls` meter plain cube + STL cube and
  imperial plain cube + STL cube with `--convert-unit`
  (merged meters-first decision; converted plain object
  keeps its negative z, the STL partner is grounded).
- `--orient 1` composed with `--convert-unit` on the arranged
  route: singular meter plain cube (100^3 grounded at z 0),
  imperial plain cube (25.4^3 grounded), imperial and meter
  plain tetrahedra (oriented volumes grounded at z 0; the
  meter tetrahedron orients to 136.603^2x57.735), a translated
  meter cube (byte-identical to untranslated), the forced
  `--arrange 1` form (byte-identical to omitted), a
  multi-object imperial file (converted oriented
  tetrahedron grounded beside its unscaled oriented 20^3
  partner), and plural meter cube, imperial cube, and
  imperial tetrahedron with an STL partner. Orientation
  grounds through the oriented scaled mesh, so the unscaled
  plain instance z each converted object carries into the
  loader does not reach the bytes.
- Control: plain arranged without conversion (byte-equal
  at base; STL arranged conversion and plain raw conversion
  keep their existing witnesses).

At base the included cases fail in Ares with exit 254
(`unsupported STL export option --convert-unit`) while
Native exits 0. No witnesses assert refusals.

## Deferred behavior

- Arranged plain `--orient 1` without conversion at
  unconverted tiny scale (imperial/meter tetrahedron files
  through the restored placement model): orientation
  selection there is a separate composition from the
  converted route above and stays out of scope.
- OBJ inputs everywhere (no parser in either loader;
  upstream `Format/OBJ.cpp` + `Format/objparser.cpp` via
  `Model.cpp:357-360`), STEP and other dispatched formats.
- Plural non-STL arranged placement beyond plain+STL mixes
  (accepted): the remaining form is OBJ+STL, which is the
  OBJ item above.
- Project/BBL 3MF inputs on this route: the plain subset
  (`check_plain_xml`) only, unchanged.
- Slice-subcommand `--export-stl(s)` export flags (separate
  adapter path), unchanged.

## Scope limits

Top-level `--export-stl` (singular) and `--export-stls`
(plural) on plain metadata-free 3MF inputs (the
`check_plain_xml` subset) mixed with STL inputs, arranged
route only (omitted/auto/forced arrange), `--convert-unit`
with or without `--orient 1` (`--orient 0` and `--orient 2`
ride the no-orient composition). Everything in Deferred stays
refused loudly where it is refused today, except the tiny-scale
oriented route above, which keeps today's behaviour.

## Fixtures

Plain inputs are generated in-test in the minimal plain 3MF
form of the existing plain witnesses (cube objects at meter
and imperial file sizes, the scalene tetrahedron at imperial
and meter scale, a translated meter cube, and a two-object
imperial file with a 20^3 partner); the plural STL partner is
generated in-test as on the arranged plain route. Native
outputs are produced at run time only; no Native bytes are
committed.
