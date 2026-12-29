# Directory custom-gcode entries in saved 3MFs

## Upstream source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Format/bbs_3mf.cpp:2002-2015,2083-2085`: the importer
  iterates central-directory entries and dispatches
  `Metadata/custom_gcode_per_layer.xml` by name.
- `src/libslic3r/Format/bbs_3mf.cpp:3414-3417`:
  `_extract_custom_gcode_per_print_z_from_archive` only parses the member
  when it has payload; a directory entry marked by the ZIP external
  attribute (`0x10`) or a trailing `/` is not treated as a custom-gcode
  XML file.
- The ZIP central directory carries the directory flag in the external
  attributes field (`miniz` exposes it through `mz_zip_archive_file_stat`).

## Ares destination boundary

- `project/archive/central.rs` records `is_directory` from the central
  directory external attribute or a trailing `/`.
- `project/archive.rs::entry_is_directory` exposes it;
  `project/plate_custom_gcodes.rs::load` ignores directory entries when
  selecting the custom-gcode member.

## Included and deferred

Included: directory entries named like the custom-gcode file are ignored
on load and export like native. Deferred: none.
