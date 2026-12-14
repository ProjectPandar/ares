# Plain 3MF geometry from the project loader

## Boundary and upstream behavior

Upstream has one 3MF loader for every route
(`_BBS_3MF_Importer::_load_model_from_file`,
`src/libslic3r/Format/bbs_3mf.cpp:1794`). The behaviors this change ports
onto the plain `--export-3mf` route are the ones that loader and the
writer already share with the saved route:

- the object name is the `name` attribute, else `"Object_" + (index + 1)`
  (`bbs_3mf.cpp:2298-2304`);
- the mesh is centred in double (`Model.cpp:2793-2808`: shift is the
  bounding-box centre in double, vertices offset by `-(float)shift`);
- a build-item matrix that is non-finite or not invertible leaves the
  instance at identity (`_apply_transform`, `bbs_3mf.cpp:4464-4472`);
- the single-volume fold transfers the centered volume offset to the
  instance (`bbs_3mf.cpp:2337-2358`);
- the writer prints model vertices with float `max_digits10` precision
  (`bbs_3mf.cpp:7147-7151`) and `source_offset_*` with double precision
  (`:8296-8301`, `:8384`).

Rust destination: `crates/ares-core/src/project/export/geometry/load.rs`
(the plain route's geometry decomposition). The geometry, name, source
offset, and instance transform then come from the project loader
(`crate::load_project`, the `project/load` graph/assemble path the saved
route uses), which already implements the naming, centring, and fold
above. The plain route keeps its own admission, settings, and placement.

## Current Ares gap

The plain loader parses the model a second time and decomposes it itself:
it centres in f32 (`Mesh::center`), folds unconditionally, applies the
transform guard only in its own parser, and writes vertices at reduced
precision (`use_f32_vertices = false`). Measured against Native, these
diverge on unnamed objects outside the filename-naming case already
handled here, on meshes whose f32 and double centres differ, and on
vertex/source-offset print precision.

## Contract

Extend only the plain route's geometry sourcing:

1. `geometry::plain` keeps every existing admission check unchanged:
   archive-member allowlist, the one root relationship, one mesh object
   and one build item, root-metadata names, color groups, `pid`/type, item
   printable/path, facet guards, and the embedded-settings parse
   (including the malformed-settings continuation).
2. The mesh (vertices, faces), object name, `source_offset`, and instance
   transform come from `load_project` over the same archive, and the
   merged mesh is written with `use_f32_vertices = true`, as on the saved
   route. The project loader's settings step carries the same
   record-and-continue behavior (`bbs_3mf.cpp:2806-2810`), so a malformed
   settings member still loads geometry there too; there is no plain-only
   bypass.
3. The merged instance transform passes the `_apply_transform` check
   (`bbs_3mf.cpp:4464-4472`): a non-finite or rank-deficient linear part
   becomes identity before the volume transform composes.
4. Placement is unchanged: the plain route's Z grounding
   (`Model.cpp:1644-1672`) still applies on non-bbl inputs after the
   merged transform; bbl inputs keep their build placement. Settings
   sourcing (embedded, metadata-only defaults, no-metadata defaults,
   CLI presets) and the single-object arrange outcome are unchanged.

## Included and deferred behavior

Included: geometry/name/precision parity for every currently admitted
plain shape (embedded-settings, metadata-only, defaults-only, and
malformed-settings inputs), witnessed by the existing plain suites plus
a generated f32/f64-centre input whose centre differs between f32 and
double arithmetic.

Deferred, each with its upstream reason:

- Several objects and components objects: upstream assembly
  (`bbs_3mf.cpp:2257`, `:2317`) and the non-bbl instance split
  (`:2140-2185`) are separate slices on top of this merge.
- Non-finite build matrices through the project loader's own parser
  (`Transform3d::parse_3mf`): porting `_apply_transform` into that parser
  is the companion change this slice stacks on; until it lands, such
  inputs fail the project load and stay refused here, while singular
  matrices keep the seam check in contract item 3.
- The plain STL-export loader's placement arithmetic: separate slice.
- `model_settings.config` without `project_settings.config`: saves route
  admission (`crates/ares-core/src/project/load.rs:205-211`). Separate
  slice.
- Empty `<build/>` and ill-formed model XML: Native refuses both
  (`src/libslic3r/Model.cpp:500-501`, `:495`); guards unchanged.

## Verification

Public-API parity in both lanes (official and seeded): the existing plain
export suites (embedded settings, metadata-only, defaults-only,
Slic3r_PE members, malformed settings, build transforms) must keep
passing member-for-member under ordered compare, and a generated
f32/f64-centre case must move from differing to member-equal. The
singular-build-matrix case already in the build-transform suite pins
contract item 3.
