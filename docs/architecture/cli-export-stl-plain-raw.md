# Top-level raw-route plain 3MF `--export-stl` (`--arrange 0`)

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Model.cpp:467-472` `read_from_file` dispatches every
`.3mf` input to `load_bbs_3mf(...)`; there is no per-action input
format gate. `src/OrcaSlicer.cpp:5051-5066` maps `--arrange 0` to
`need_arrange = false` (`:5057`), `:6398-6412` runs
`export_models(IO::STL)` for both export actions, and
`:8332-8366/:8440-8467` names each output `obj_<n>_<object.name>.stl`
(`:8463-8464`, with `input_file` only when the object name is empty).

Object naming for metadata-free (“plain”) files happens in
`src/libslic3r/Format/bbs_3mf.cpp`. The archive walker stores the
input stem in `m_name` (`:1851`) and, for a third-party
single-object model, renames the front object to it during XML
parse (`:3758-3763`, gated by `!m_is_bbl_3mf &&
!_is_published_3mf()`, `:1286-1289`). The post-parse assemble loop
(`:2201-2210`) then unconditionally overwrites the name for
metadata-free files at `:2298-2304`: the object's `name` attribute
when non-empty, otherwise `"Object_" + (index + 1)`. The stem
rename is therefore dead, and measured Native exports follow the
assemble rule: identical bytes under different filenames export
under the object name; an empty name exports as `Object_1`.

## Plain classification

Fixture inputs are minimal 3MF core-spec packages as written by a
third-party tool: `[Content_Types].xml`, `_rels/.rels` with one
model relationship to `3D/3dmodel.model`, and a millimetre `<model>`
whose resources are plain `<object><mesh>` elements and whose build
items are printable, `auto_drop`, and translation-only or
identity. They carry no Bambu/Orca metadata (`orca_*` keys, plate
metadata, slicer settings), which is exactly the upstream plain
path above (`!m_is_bbl_3mf && !_is_published_3mf()`).

Ares classifies the same subset in
`crates/ares-core/src/project/export_stl/geometry.rs::plain`:
archive members limited to the three above, one root model
relationship, then `check_plain_xml` rejecting DOCTYPEs, elements
outside `model/resources/object/mesh/vertices/triangles/build/item`
with their core attributes, followed by printable/`auto_drop`/
translation-only build items and mesh-only objects. Anything
outside that subset stays an unsupported-feature error, unchanged.

## Ares destination

- `crates/ares-core/src/project/export_stl/geometry.rs::plain`:
  drop the count==1 input-stem naming rule. Every object is named
  by the assemble rule (`bbs_3mf.cpp:2298-2304`): non-empty object
  `name`, else `Object_<1-based position>`. The `leaf_name` safety
  check applies to explicit names; the generated fallback is safe
  by construction. Geometry, centering/grounding
  (`Mesh::imported`) and the winding flip are unchanged.
- `crates/ares-cli/src/export_stl.rs::run_direct`: the singular
  non-STL deferral admits `.3mf` only on the raw arm
  (`--arrange 0`). Omitted/auto arrange keeps today's refusal for
  singular plain (the default-arranged arm needs a non-STL arranged
  loader). The orient (`--orient != 0`) and convert-unit guards
  already refuse non-STL raw combinations and stay as they are.

## Included behavior

Witnesses are byte-compared against Native in both lanes (official
and seeded), including stderr, the complete file inventory, and
`report/result.json` modulo time fields:

- `--export-stl --arrange 0` on `plain.3mf` (object `cube`, stem
  `plain`) exports `obj_1_cube.stl`.
- `--export-stl --arrange 0` on `altstem.3mf` (identical bytes to
  `plain.3mf`, different filename) exports the same
  `obj_1_cube.stl` — the stem discriminator.
- `--export-stl --arrange 0` on `noname.3mf` (empty object name)
  exports `obj_1_Object_1.stl`.
- `--export-stl --arrange 0` on `multi.3mf` (objects `alpha`,
  `beta`) exports both objects in build order.
- Plural `--export-stls --arrange 0 plain.3mf cube10.stl`: the
  plain object's output stem changes from the input stem to
  `cube`; contents were already byte-equal.
- Raw STL control (`--export-stl --arrange 0 cube10.stl`) is
  unchanged.

No witnesses assert refusals: arms Native accepts but Ares does not
yet port (default-arranged plain, plain with `--orient` or
`--convert-unit`) are deferred behavior, not pinned states.

## Deferred behavior

- Plain 3MF on the default arranged route (singular and plural):
  needs a non-STL arranged loader (Native places it on the bed).
- `--orient` / `--convert-unit` with plain inputs: volume rotation
  composition and unit inference over plain volumes.
- OBJ alias `obj_1_step-tower.obj.stl`: parser in both loaders.
- Plural non-STL arranged placement generally; STEP; slice-
  subcommand `--export-stl(s)` (separate adapter path).

## Fixtures

Committed tracked inputs under
`tests/parity/export-stl-plain-raw/` (`plain.3mf`, `altstem.3mf`,
`noname.3mf`, `multi.3mf`), included with `include_bytes!` at test
time; never built during tests. `plain.3mf` and `altstem.3mf` are
byte-identical copies (the stem discriminator is the filename the
test writes them under). Native outputs are produced at run time
only; no Native bytes are committed.
