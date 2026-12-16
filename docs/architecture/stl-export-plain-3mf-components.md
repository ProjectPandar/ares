# Plain-3MF component and repeated-instance STL export

## Boundary and upstream behavior

This slice completes the plain-3MF STL export routes
(`--export-stl` and `--export-stls`) for component resources and repeated
build items on top of `stl-export-plain-3mf-preflight.md`. It follows
OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

A plain 3MF load creates one instance per build item on the item's root
object (`bbs_3mf.cpp:4361-4392`). The other-vendor split runs only when
the root metadata is not BBL-family (`bbs_3mf.cpp:2140-2188`): an object
with several instances keeps instance 0 on the original and appends one
copy per remaining instance while popping from the back. Each copy keeps
its split-time name, which is the input file stem when the model had one
root object and otherwise the XML `name` attribute, possibly empty
(`bbs_3mf.cpp:2257-2317`, `:3758-3763`; see also
`3mf-plain-components-export.md`).

Components expand through the project loader's normal component walk.
The loader resolves each component transform into the volume transform
and folds a sole volume's offset into the instance
(`bbs_3mf.cpp:2337-2358`, `:5171`, `:5212`). BBL-family inputs keep
every build-item instance on its resource object without the split.
Non-BBL inputs split repeated instances before bed placement and
arrangement.

`CLI::export_models` enumerates final model objects and calls
`Slic3r::store_stl` for each one (`OrcaSlicer.cpp:8332-8374`).
`ModelObject::mesh()` merges all model-part volumes under every retained
instance transform (`Model.cpp:1675-1703`), so one STL is written per
object, not per instance. Arrangement and orientation act on the
retained instances before that merge: arrange places each build item
independently, while orientation rotates volumes and grounds the object
across all its instances.

The output name comes from `output_filepath` (`OrcaSlicer.cpp:8440-8467`):
it prefixes `obj_<one-based-object-index>_` to the object name and
appends `.stl` unless the resulting name already ends in `.stl`. An
empty object name falls back to the resolved absolute input path. For a
non-BBL split copy whose XML name is empty, this produces a nested
relative path such as `out/stl/obj_3_/path/to/input.3mf.stl`. The writer
does not create those intermediate directories; `STL.cpp:43-57` logs
`its_write_stl_binary: Couldn't open <path> for writing`, skips that
artifact, and the CLI still exits 0.

## Ares destination

- `project/export/geometry/load.rs` owns the shared plain-input load:
  archive and XML admission, embedded settings and metadata, project
  component expansion, the non-BBL repeated-instance split with its
  instance labels and copy names, and `plain_loaded_object` returning
  each object's component-expanded volumes and retained instances. The
  3MF export route and the STL export route both consume this shared
  load instead of carrying separate copy/instance semantics.
- `project/export_stl/geometry.rs` loads plain 3MF geometry through the
  shared preparation and `plain_loaded_object`. It keeps only the
  STL-specific checks and conversion: exactly one model-part volume per
  object, printable automatic-bed instances, safe names (empty names
  fall back to the resolved input path), inferred unit conversion, and
  construction of the STL mesh. BBL-family input keeps every loaded
  instance in loader order; non-BBL input reaches this layer already
  split.
- `project/export_stl/geometry/mesh.rs` carries all retained instance
  transforms per plain object. Non-BBL input grounds each instance;
  BBL-family input stays ungrounded at load. Raw export merges all
  retained instance transforms into one triangle stream per object. A
  resolved CLI input path is retained for the empty-name
  `output_filepath` fallback.
- `project/domain/stl_units.rs` and the plain orientation model carry
  every retained instance transform into the project used for
  arrangement and orientation, so each build item participates
  independently. Arranged placement returns per-object instance groups;
  the export merges every final instance transform of an object before
  writing its single STL artifact.
- `crates/ares-cli/src/export_stl.rs` passes each input's resolved CLI
  path alongside its basename and relies on the existing failed-open
  log path handling to emit the Native-compatible
  `its_write_stl_binary` record and continue.

## Contract

1. Plain 3MF loading uses the shared plain loader for archive admission,
   component expansion, and repeated build-item handling. Post-load STL
   checks still require exactly one expanded volume per object, safe
   nonempty names or an empty fallback, printable automatic-bed
   instances, and the existing supported volume shape; the
   single-volume component fixtures in this slice each expand to one
   volume per object.
2. BBL-family plain input keeps repeated instances on their resource
   object in loader order. Each instance participates independently in
   `--arrange` and `--orient`; each final object's STL merges all of its
   transformed instances in instance order.
3. Non-BBL plain input is split by the shared loader before conversion:
   originals keep instance 0, copies append in pop-back order, and each
   copy takes the filename stem for a single-root model or the XML name
   attribute otherwise. Arrangement default remains enabled for this
   input, matching upstream's non-BBL bed placement.
4. One STL artifact is produced per final model object in arranged model
   order. The filename is `obj_<index>_<object-name>` with `.stl`
   appended when missing. When the object name is empty, the fallback is
   the resolved absolute input path, matching upstream
   `output_filepath`; nested parent directories are not created.
5. A failed STL file open logs the exact
   `its_write_stl_binary: Couldn't open <path> for writing` record, skips
   that artifact, writes no file there, and keeps exit code 0. The path
   uses the output directory (`<outputdir>/stl` for `--export-stl`, the
   explicit `--export-stls` directory otherwise) joined with the empty
   name fallback, exactly as upstream.
6. Existing single-instance plain routes, saved-project routes, raw
   routes, unit conversion, embedded-settings diagnostics, and the
   archive/XML tolerance introduced by the previous plain preflight
   remain unchanged.

## Deferred behavior

- Multi-volume component trees that expand one root object to several
  model-part volumes remain outside this slice; the measured component
  fixtures each expand to one volume per object.
- External component parts referenced through relationships or `p:path`
  remain unchanged.
- Additional admission changes beyond the shared project loader's
  existing plain behavior remain unchanged.

## Verification

The parity test exercises the six component/repeated-instance fixtures
under `tests/parity/three-mf-geometry-import/` across the eight routes
(`--export-stl`/`--export-stls` times plain, arrange, orient, repair),
comparing Native and Ares exit code, stderr, inventory, STL bytes, result
report, and normalized diagnostic logs in both `official` and `seeded`
lanes. Log normalization replaces the run-local absolute input path so
the failed-write suffix `obj_3_<input>.stl` and exact log record remain
asserted. Existing single-object plain controls remain green.
