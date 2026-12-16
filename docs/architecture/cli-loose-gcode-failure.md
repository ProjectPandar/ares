# Report a loose G-code export failure on the current plate

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
sets the print parameters before export. It adds the plate to the completed
list only after export succeeds (`src/OrcaSlicer.cpp` lines 6927–6932,
7180–7193 and 7273). On a standard exception, lines 7280–7285 log the
plate number, print the exception to stderr and report −100 at the current
plate. The Linux report in the output directory retains the settings. If the
directory cannot be created the report is absent. A later 3MF export cannot
publish an archive after this failure.

## Three ways to fail

All paths in this section are relative to `src/libslic3r`.

- A directory at `plate_1.gcode` makes `Print.cpp` lines 3982–3986 and
  `PrintBase.cpp` lines 94–119 process the project's filename format.
  Before export, `Print.cpp` lines 5651–5680 and 5848–5856 supply
  `initial_tool` as a string. The default format at `PrintConfig.cpp`
  lines 5873–5878 uses it to index a filament vector. The index check at
  `PlaceholderParser.cpp` lines 1851–1856 fails. The parser identifies the
  expression on the source line and `PrintBase` adds the template context.
  A valid format instead supplies the filename inside that directory.
  `PrintBase.cpp` lines 37–103 overlay the input name and statistics on
  the print configuration. `Print.cpp` lines 5651–5699 also provide the
  plate, model, nozzle counts and first used filament name.
  In `PrintBase.cpp` lines 37–75 the object and instance counts use
  printable instances. Each printable object contributes the percent scale
  of its last printable instance. The first printable object supplies the
  object name and the input name falls back to its source file. Lines 86–100
  supply the Orca version and append `.gcode` to an extensionless name.
- A missing grandparent prevents the single directory creation at
  `GCode.cpp` lines 2904–2908. The Boost error names the immediate parent.
- A blocked `plate_1.gcode.tmp` prevents the temporary output from opening
  at `GCode.cpp` lines 2911–2937. The writer logs the detail before throwing.
  The CLI records the plate error after it. The file normally closes at 2965
  and moves to the requested name at 3084.

## Rust boundary

Use `ares-cli/src/gcode_file_sink.rs` for the selected sink in
`direct_project.rs` and loose writes in `export_3mf/`. Route errors through
`SliceError::Slicing` and the invocation's diagnostic log. In
`ares-core/src/project_slice/gcode_emit/` use the template renderer and
expression parser to locate and report the invalid index. Use the same
placeholder base as the G-code templates and apply the output filename
overrides before rendering. The CLI checks the directory and publishes a
successful filename there. Nested generated paths, multiple plates, buffered
replacement, late storage errors and concurrent writers are outside this change.
Defer `{user}` because `PlaceholderParser.cpp` lines 145–149 read the host
user from the environment. Generation metadata carries only the timestamp
and the platform-neutral core has no access to the host environment.

Compare official and seeded Native runs on fresh saved inputs with and
without archive export. Check exit, streams, entire log, report location
and bytes apart from timing, blocked entries and absence of products.
The existing missing-grandparent case should require equal exit codes.
Also compare a successful custom format using layer height and plate name,
including the nested G-code and report. Check a second format without an
extension on a saved input with a non-printable first instance.
