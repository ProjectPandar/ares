# STL export when a file cannot be opened

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
selects the export directory and object paths in `src/OrcaSlicer.cpp`
lines 6398–6411, 8348–8366 and 8440–8496. Failure to prepare the directory
can end the action with −11. Once the directory is available, the binary
writer opens each file in `src/libslic3r/TriangleMesh.cpp` lines 241–243
and 1793–1798. When opening fails, `its_write_stl_binary` logs the path at
error level and returns false.

Both `store_stl` overloads in `src/libslic3r/Format/STL.cpp` lines 43–56
return success for that call. The CLI continues the object loop, leaves
the blocking entry intact and writes its usual success report at lines
8130–8142 of `OrcaSlicer.cpp`.

In `crates/ares-cli/src/export_stl.rs` split opening the file from writing
the bytes. Use the existing `ExportRequest` diagnostic log for an open
failure and continue with the remaining objects. Preserve directory
creation, STL serialization and the success report. Changes to directory
error text and failures after a successful open are outside this slice.

Compare live Native singular and plural exports with a nonempty directory
at the requested filename. Check both streams, the report, the inventory,
the blocked entry and the entire diagnostic. Include redirected logging
and fatal-only diagnostics.
