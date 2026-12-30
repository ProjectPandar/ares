# Model file open boundary (TODO 625 slice A)

`Model::read_from_file` (`OrcaSlicer/src/libslic3r/Model.cpp:318-516`) chooses
the loader by lowercase file suffix, then `Plater::priv::load_files`
(`slic3r/GUI/Plater.cpp:9835-10001`) and
`Plater::priv::load_model_objects` (`:10316-10475`) name, orient, clean,
convert, merge and place the loaded model.  Slice A adds a single core
boundary for this sequence; browser scene and plater inputs pass the file name
with the bytes.

## Read and finish

`project::model_file::read_model_file(filename, bytes)` parses once and returns
`LoadedModelFile` with typed `ModelFileInfo`:

- `format`: `Stl`, `Oltp`, `Obj`, `Amf`, `Drc`;
- `object_names`, `use_inches` (AMF inch attribute), `zero_volume_removed`,
  `unit_hint` (meters or inches, from the `Model` volume thresholds),
  `multipart`, `colors_dropped` and `must_not_center` (all AMF).

The existing readers are reused (`stl`, `stl::load_oltp`, `project::obj`,
`project::amf`, `project::drc`); the AMF read mode keeps `use_inches`, does
not synthesize instances, and drops AMF config metadata as
`Model::read_from_file` does when no config is passed.  Empty names are
filled with the file name; an empty `Model` is an error
(`The supplied file couldn't be read because it's empty.`), an unreadable file
is `Loading of a model file failed.`, and an unknown suffix is
`Unknown file format: input file must have .stl, .obj, or .amf(.xml)
extension.`  OBJ reader error texts stay unchanged.

`finish_model_file(loaded, decisions, preferred_orientation, bed_center)`
consumes the same parsed value without touching the bytes again.  It follows
the Plater order: rotate every object by `preferred_orientation` around Z and
recenter its raw bounds; remove zero-volume objects; convert AMF inches by
25.4 unconditionally; apply the selected meters/inches small-object conversion;
convert a multipart model when requested; recenter non-AMF/non-3MF objects;
ground instances; then `load_model_objects`: objects without instances are
centered, get one instance at the bed centre with the grounded Z, while
objects with instances keep their constellation offsets and are only grounded.
No window strings are produced in core; the caller formats messages from the
typed info and decisions.

## Browser entries

Wasm scene and plater entry points take the file name alongside bytes and use
this boundary for `.stl`, `.oltp`, `.obj`, `.amf` (including zipped AMF) and
`.drc`; `.3mf` and `.step`/`.stp` stay on their existing routes.  STL scene
geometry, matrices, format and slice output are unchanged; the scene object
name uses the file name as upstream does.  Coloured or textured OBJ geometry
loads and reports `colorsDropped = true` because the texture importer is
outside slice A.  The two-phase handle keeps the parsed value between
`readModelFile` and `finishModelFile`, so a question does not re-read a large
file.

## Evidence

The original's `Model` functions are called in `Plater::load_files` /
`load_model_objects` order by the `model-file` program built beside
`three-mf-import` in `tools/chain-probe/three-mf-import.nix`, with scripted
answers, writing a 3MF and a JSON info record. The parity suite
(`crates/ares-cli/tests/orca_parity/model_file_probe.rs`) compares Ares
against that probe on generated STL/OLTP/OBJ/AMF/DRC files (at least 300
random files across formats, constellations, multiple volumes, unit
thresholds, zero-volume parts, mixed-case and non-ASCII names, damaged inputs
and preferred orientation), rather than pinning transforms in tests.
