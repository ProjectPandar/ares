# Create the G-code directory during a combined export

When a slice requests both `--outputdir out` and `--export-3mf model.3mf`,
the first product written is the loose G-code. OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) chooses the plate filename
at `src/OrcaSlicer.cpp` lines 7184–7193. `src/libslic3r/Print.cpp` lines
3982–3986 and 4016 pass it to `GCode::do_export`. In `GCode.cpp` lines
2904–2916, a missing parent is created with one `create_directory` call.
A successful creation produces the error-level parent warning before the
temporary file opens. An existing directory produces no such record.

The CLI records the completed plate at line 7273 and prefixes the project
name at 7369–7371. It saves the project at 8081–8082 and writes the success
report at 8130–8136. A missing grandparent still prevents publication.

In `crates/ares-cli/src/export_3mf.rs` use the existing
`gcode_file_sink::prepare_parent` with the invocation's diagnostic log
when publishing loose bytes from a saved project, plain 3MF or single STL.
Keep archive-only export and errors before publication unchanged. G-code
open errors and their messages have a separate scope.

Compare each route with live Native using a missing directory and retain
the existing-directory controls. Verify the warning, output inventory,
plate report, loose G-code and sliced archive. Check that each embedded
G-code payload is identical to the corresponding loose file.
