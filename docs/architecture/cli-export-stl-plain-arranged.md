# Plain 3MF on the default arranged `--export-stl` route

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/libslic3r/Model.cpp:472`: `read_from_file` dispatches `.3mf`
to `load_bbs_3mf(...)`, the same loader for every 3MF. There is no
input-format condition in the export path:

- `src/OrcaSlicer.cpp:1545` initializes `need_arrange = true`;
  `:5051-5066` the `--arrange` transform: `0` -> `false` (`:5057`),
  `1` -> `true` (`:5061`), other values leave it untouched.
- `:5619` the arrange block runs over the merged model
  (`m_models[0]`) whenever `need_arrange` holds, for every loaded
  object regardless of source format.
- `:6398-6412` `export_stl` / `export_stls`:
  `add_default_instances()` then `export_models(IO::STL[, dir])`.
- `:8332-8366` `export_models` iterates model objects with a
  1-based index; `:8440-8467` `output_filepath` writes
  `obj_<index>_<object name>.stl`.

For metadata-free plain files, `src/libslic3r/Format/bbs_3mf.cpp`
`:2298-2304` names each assembled object from its `name`
attribute, else `Object_<position>` (the parse-time stem rename at
`:3758-3763` is overwritten there; already ported on the raw
route). `_generate_volumes_new` flips negative-volume triangles
(`:5343-5345`) and calls `object.add_volume(...)` (`:5346`), and
`ModelObject::add_volume` centers the volume geometry after
creation (`Model.cpp:1389-1413` ->
`center_geometry_after_creation`, `:2793-2810`): the same
bbox-centering STL imports receive. The single-volume correction
at `bbs_3mf.cpp:2337-2358` then moves the volume world offset into
the instance offset. Arrange recomputes instance offsets from bed
geometry, discarding that loaded offset; measured on the arranged
route below, a build item translated `(30,40,0)` exports at the
same arranged position `[123,123,0]` as the untranslated item.

The two operations that run before arrange do keep format-state
this slice does not port (see Deferred): `--convert-unit` at
`OrcaSlicer.cpp:4961-4972` over `Model.cpp:978-1041` (per-object
threshold scaling; plain volumes keep an unscaled center), and
`--orient 1` execution at `OrcaSlicer.cpp:5270-5288` calling
`orientation::orient` (`Orient.cpp:625-636`: rotate volumes, then
`center_around_origin` + `ensure_on_bed`,
`Model.cpp:1883-1896`, `:1958-1966`) over the loaded instance
offsets.

## Ares destination

- `crates/ares-cli/src/export_stl.rs::run_direct` is the admission
  site. The singular guard (`blocked`, `:88-93`) admits `.3mf`
  only on the raw arm today; `arrange_default` (`:143`) requires
  all-STL inputs. This slice admits plain 3MF inputs onto the
  arranged arm for both the singular and plural actions (the
  plural default currently exits 0 with raw placement, which is
  wrong bytes, not a refusal), and re-keys the orient (`:151`) and
  convert-unit (`:166`) guards so plain stays refused there while
  STL behavior on both arms is unchanged. The forced-arrange guard
  (`:149`) needs no change: singular and plural plain reach
  `arrange_default` and are admitted through the same arm.
  Singular non-3MF non-STL inputs keep today's loud
  deferral/`Unknown file format` split; plural non-STL non-plain
  inputs keep today's behavior outside the arranged arm.
- `crates/ares-core/src/project/export_stl.rs`:
  `export_stls_arranged_inner` (`:82`) currently refuses non-STL
  at `:118` and builds placement models only via
  `ImportedStl::read` (`:131`, STL parser). For a `.3mf` input it
  instead builds one placement model per plain mesh from the
  already-loaded export meshes, through a helper in
  `geometry.rs` beside `plain()`/`load()`
  (`geometry.rs:126-143`, `:201`): restore each mesh's raw
  vertices (centered vertex + stored bbox center, the same
  restoration `arranged_vertices` at `geometry.rs:71` performs),
  build a `crate::Model` (`InputFormat::ThreeMf`) from its faces,
  and call `ImportedStl::from_model` with the mesh's `its_volume`
  and its object name. Placement computation
  (`arranged_instance_placements`), pool matching by object name,
  arranged-order artifact enumeration, and
  `obj_<arranged index>_<name>.stl` naming are unchanged.
  STL inputs keep the `ImportedStl::read` path.
  A plain input carrying a unit in the arranged inner stays
  unsupported in core (the CLI refuses `--convert-unit` with plain
  on this arm first).
- No other core changes: plain geometry loading, centering,
  winding flip, naming, and the raw routes are unchanged.

## Included behavior

Witnesses are byte-compared against Native in both lanes
(official and seeded), including stderr, the complete file
inventory, and `report/result.json` modulo time fields:

- Singular `--export-stl` with `--arrange` omitted on the tracked
  plain single-object file (object `cube` 10^3 -> arranged
  `[123,123,0]`).
- Singular `--arrange 1` on the same file (byte-identical to
  omitted in Native).
- Singular empty-name plain (tracked fixture ->
  `obj_1_Object_1.stl` arranged).
- Singular multi-object plain (tracked fixture `alpha` 10^3 +
  `beta` 20^3 -> arranged order `obj_1_beta.stl` `[124,118,0]`,
  `obj_2_alpha.stl` `[112,123,0]`).
- Singular plain tower 10x10x120 (generated in-test -> arranged
  `[123,123,0]`).
- Singular plain cube with a translated build item (generated
  in-test, translation 30,40,0 -> same arranged position as
  untranslated).
- Plural `--export-stls` plain + STL cube on the default route
  (plain arranged `[123,129,0]`, cube `[123,117,0]`), and the
  same pair with `--arrange 1`.

At base these fail in Ares: the singular cases exit 254
(`unsupported STL export input format .3mf: deferred`), the
plural forced case exits 254 (`--arrange`), and the plural default
exits 0 with raw `[0,0,0]` contents. No witnesses assert
refusals: arms Native accepts but Ares does not yet port are
deferred behavior, not pinned states.

## Deferred behavior

- `--orient` with plain inputs on either arm: execution at
  `OrcaSlicer.cpp:5270-5288` / `Orient.cpp:625-636` composes
  volume rotation with the loaded instance offsets
  (`bbs_3mf.cpp:2337-2358` correction), which the STL-shaped
  placement model does not reproduce (measured raw tower
  `[0,-55,0]`, arranged `[123,68,0]`). The core orient gate
  (`export_stl.rs:240`, `"STL export orientation requires STL
  input"`) and CLI guard keep plain refused.
- `--convert-unit` with plain inputs on the arranged route:
  `OrcaSlicer.cpp:4961-4972` decides meters-then-imperial over
  the model (`Model.cpp:978-1041`) and scales geometry while a
  plain volume's center stays unscaled; composed with arranged
  placement this measures a meter `0.1^3` cube at
  `[78,78,-49.95]` (100 mm, z ungrounded). CLI guard keeps it
  refused; the raw singular plain convert route (already ported)
  is unchanged. Plural/multi-input plain `--convert-unit` on
  either route stays refused as today.
- OBJ inputs everywhere (no parser in either loader); STEP and
  other dispatched formats.
- Cut objects under `--convert-unit`
  (`Model.cpp:985-995`): no input loadable on this route carries
  a `cut_id` (cut info applies only from slicer-pe project
  metadata, `bbs_3mf.cpp:2322-2333`, which the plain subset
  rejects), so the `is_cut` all-parts condition is unreachable
  here; revisit when a project loader exists on this route.
- Duplicate object names inside one multi-object plain file
  (arranged placement matching is by object name).
- Slice-subcommand `--export-stl(s)` export flags (separate
  adapter path), unchanged.

## Scope limits

Top-level `--export-stl` (singular) and `--export-stls` (plural)
on plain metadata-free 3MF inputs (the `check_plain_xml` subset)
mixed with STL inputs, default/forced arrange only. The
`--allow-rotations` / `--align-to-y-axis` arrange options ride the
existing tuple into the same placement computation unchanged; the
witnesses above pin default and forced arrangement. Everything in
Deferred stays refused loudly where it is refused today (plural
plain on the arranged arm is the one behavior change: it was
exiting 0 with raw bytes and now arranges like Native).

## Fixtures

Tracked inputs under `tests/parity/export-stl-plain-raw/`
(`plain.3mf`, `noname.3mf`, `multi.3mf`), included with
`include_bytes!` at test time; tower and translated plain files
are generated in-test in the same minimal plain 3MF form as the
existing plain witnesses. Native outputs are produced at run
time only; no Native bytes are committed.
