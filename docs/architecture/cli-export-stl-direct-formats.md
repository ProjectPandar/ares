# Direct-format STL export

Upstream reference: OrcaSlicer v2.5.0 (`OrcaSlicer.cpp`, `Model.cpp`,
`Format/OBJ.cpp`, `Format/AMF.cpp`, `Format/svg.cpp`, `Format/STL.cpp`).
Ares destination: `crates/ares-core/src/project/export_stl/`,
`crates/ares-core/src/project/obj.rs`,
`crates/ares-core/src/project/amf.rs`, and the CLI export route in
`crates/ares-cli/src/export_stl/`.

## Input dispatch

`Model::read_from_file` selects the loader by lower-case filename suffix
(`Model.cpp:454-604`). STL, 3MF, OBJ, and AMF inputs are loadable geometry
formats on the STL export actions. Formats without a supported loader are
rejected before any model transform, arrange, or output directory:

| Suffix | Native result | Diagnostic |
| --- | --- | --- |
| `.step`, `.stp`, `.amf.xml`, `.usd`, `.usda`, `.usdc`, `.usdz`, `.abc`, `.ply` | `-6` | `Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.` |
| `.oltp` | `-6` | `Loading of a model file failed.` |
| `.svg` | `-6` | `import SVG failed: could not parse imported SVG data.` |
| `.glb`, `.gltf`, `.fbx` | `-6` | `The file format is incompatible and cannot be parsed.` |

The caller prints `<resolved input>: <diagnostic>` on stderr and exits with
POSIX status 250. The DRC loader stays a typed deferral on this route.

## OBJ geometry

`load_obj` adds one centered model-part volume and its grounded instance
(`Model.cpp:275-340`, `:1896-1921`). Raw STL export writes the original
coordinates after grounding Z; `--orient`, `--arrange`, `--convert-unit`, and
`--repair` use the same object pipeline as STL and plain 3MF. The output name is
`obj_<index>_<basename>.stl`, including the `.obj` suffix.

## AMF geometry

`load_amf` builds one object per AMF object and applies the object instance
constellation (`Format/AMF.cpp`). Each object writes its model-part volume
geometry, with volume offsets baked before object instances, then grounded on Z
by `ensure_on_bed` (`OrcaSlicer.cpp:1978`). Horizontal coordinates keep their
AMF placement. A named object uses its `<metadata type="name">` value for the
`obj_<index>_<name>.stl` filename. An unnamed object falls back to the resolved
positional input path, so the writer fails to open the nested path, logs
`its_write_stl_binary: Couldn't open ... for writing`, leaves the output
subdirectory empty, writes a success report, and exits zero.

AMF unit conversion scales the baked volume geometry and offsets while keeping
object instance offsets fixed (`Model.cpp:1991-1998`). Orientation and
arrangement operate on the same grounding and volume transforms as the plain
3MF route.

## Included

- OBJ raw, orient, arrange, unit conversion, and repair.
- AMF named, unnamed, multi-object, shifted-Z, orient, arrange, unit
  conversion, and repair.
- Native-compatible diagnostics for unloadable model formats on direct and
  slice export routes.
