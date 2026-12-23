# Direct-format STL export

Upstream reference: OrcaSlicer v2.5.0 (`OrcaSlicer.cpp`, `Model.cpp`,
`Format/OBJ.cpp`, `Format/AMF.cpp`, `Format/DRC.cpp`, `Format/svg.cpp`,
`Format/STL.cpp`). Ares destination:
`crates/ares-core/src/project/export_stl/`,
`crates/ares-core/src/project/obj.rs`,
`crates/ares-core/src/project/amf.rs`,
`crates/ares-core/src/project/drc.rs`, and the CLI export route in
`crates/ares-cli/src/export_stl/`.

## Input dispatch

`Model::read_from_file` selects the loader by lower-case filename suffix
(`Model.cpp:353-486`). STL, `.oltp`, 3MF, OBJ, AMF, and DRC inputs are loadable
geometry formats on the STL export actions. Formats without a supported
loader are rejected before any model transform, arrange, or output directory:

| Suffix | Native result | Ares STL export result |
| --- | --- | --- |
| `.step`, `.stp`, `.amf.xml`, `.usd`, `.usda`, `.usdc`, `.usdz`, `.abc`, `.ply` | `-6`: `Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.` | same `-6` diagnostic |
| `.oltp`, valid binary STL with 256-byte header | exit 0; STL file written | loaded through the same STL pipeline |
| `.oltp`, invalid | `-6`: `Loading of a model file failed.` | same `-6` diagnostic |
| `.glb`, `.gltf`, `.fbx` | valid files load through Assimp; `-6` only on parse failure | typed refusal, exit 254: `unsupported model format .<ext>: Assimp import pipeline is not ported; byte-exact geometry requires Triangulate, PreTransformVertices, SortByPType, and vertex merge/compaction` |
| `.svg` | valid files load through SVG/OCCT import | typed refusal, exit 254: `unsupported model format .svg: NanoSVG/Clipper/OCCT import pipeline is not ported; byte-exact geometry requires NanoSVG curve flattening, Clipper offset/union, and OCCT prism tessellation` |
| `.drc`, valid | exit 0; STL file written through the DRC loader | loaded through the shared DRC importer (`Format/DRC.cpp:39-125`) |
| `.drc`, invalid | `-6`: `Loading of a model file failed.` | same `-6` diagnostic |

For parse-failure rows the caller prints `<resolved input>: <diagnostic>` on
stderr and exits with POSIX status 250. The `.glb`, `.gltf`, `.fbx`, and
`.svg` refusal is extension-based before reading, so valid and corrupt files
get the same typed refusal; those importers are unported and their geometry is
not approximated. `.oltp` is `load_stl` with `custom_header_length = 256`
(`Model.cpp:355-356`; `deps_src/admesh/stlinit.cpp:50-110,317-329`): the
binary facet count is read at offset 256 and facets start at byte 260, so a
standard 80-byte-header STL with an `.oltp` suffix is invalid.

## OLTP geometry

A valid `.oltp` adds one centered STL model-part volume named from its input
basename (`Model.cpp:355-356`; `Format/STL.cpp:18-40`). Its raw, orient,
arrange, unit-conversion, repair, plural, and `slice` routes use the STL
object pipeline. The output name is `obj_<index>_<basename>.stl`, including
the `.oltp` suffix.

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

## DRC geometry

`load_drc` uses the shared DRC triangle-mesh reader
(`crates/ares-core/src/project/drc.rs`, `Format/DRC.cpp:39-125`) and grounds
the single model-part volume on Z like OBJ. The output name is
`obj_<index>_<basename>.stl`, including the `.drc` suffix.

## Included

- `.oltp` valid/invalid dispatch and the full STL export transform pipeline.
- OBJ raw, orient, arrange, unit conversion, and repair.
- AMF named, unnamed, multi-object, shifted-Z, orient, arrange, unit
  conversion, and repair.
- DRC raw, orient, arrange, unit conversion, and repair through the shared
  DRC importer.
- Native-compatible diagnostics for unloadable model formats on direct and
  slice export routes, and typed refusals for unported `.glb`, `.gltf`,
  `.fbx`, and `.svg` imports.
