# Positional OBJ slicing with loaded presets

## Import boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
reads positional files in `src/OrcaSlicer.cpp:1758`. `Model::read_from_file`
dispatches the case-insensitive `.obj` suffix to `load_obj`
(`src/libslic3r/Model.cpp:357–360`). `Format/OBJ.cpp:38–49,243–259`
loads an indexed mesh and adds one object named from the basename.

- `Format/objparser.cpp:19–35,674–712` reads CR or LF terminated records,
  skips leading spaces and tabs, accepts blank lines and full-line comments,
  and limits the carry between 64 KiB reads. Leave unterminated data unused.
- `objparser.cpp:141–203,207–280` reads positions in declaration order as
  doubles converted to floats. Accept `v`, `v/vt`, `v//vn` and `v/vt/vn` face
  references. Use the vertex count at the face for negative position indices
  and the final table for positive one-based indices. The suffixes supply no
  geometry here. Object and group records leave the mesh intact.
- `OBJ.cpp:86–152,215–235` keeps triangle order, splits `(a,b,c,d)` into
  `(a,b,c)` and `(a,c,d)`, rejects short and long faces, missing positions
  and empty meshes, and flips winding when the signed volume is negative.
- `Model.cpp:493–498` and `OrcaSlicer.cpp:1999–2002` turn load failure into
  `CLI_DATA_FILE_ERROR` (−6). Preserve separate file, preset, placement,
  slicing and publication errors.

## Rust destination and scope

`ares-cli/src/direct_stl/inputs.rs` selects the reader for one positional
OBJ with `--slice 1`, `--load-settings` and `--load-filaments`. Use the
existing direct placement, preset composition, reporting and publication.
`ares-core` reads the bytes, checks indices, uses `project/indexed_winding`
and builds a centered `ProjectVolume` with its original face order. Reuse
the format-independent parts of fresh model construction in `project/domain`
and `profiles/entry/load_settings`. The STL-named command path is a
compatibility shell. Keep its welding, facet repair, unit inference and
STL-specific preset overlay out of OBJ import. Propagate `SliceError::ModelRead`
with the positional path and requested report directory.

Defer textures, materials, vertex colours, authored normals, UV data,
partitioning by object or group, malformed numeric recovery and unchecked
index behavior. Leave generic format detection, default presets, unit
conversion, other plate selectors, multiple inputs, exports, the `slice`
subcommand and resident sessions unchanged.

## Public CLI comparisons

Run both Native references with the Creality Ender-3 0.4 nozzle presets,
`--slice 1 --arrange 1 --outputdir out` and the two preset options. Use
the same closed box with triangle faces, mixed positive and relative
references, and quad faces. Check each whole G-code against Native after
removing only the generated-by line. Require shell and report codes 0,
`out/result.json` and nonempty `out/plate_1.gcode`. Run the same checks
separately on a binary STL twin of the triangulated box.

For `short-face.obj`, `long-face.obj`, `out-of-range-position.obj` and
`empty-mesh.obj` in `tests/parity/model-load/`, require Linux exit 250,
`out/result.json` code −6 and no G-code. Exact diagnostic wording is
outside these comparisons.
