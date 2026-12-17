# Retained printable-area G-code write-stage obstacles

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) resolves the
plate destination before opening the write stage. `Print.cpp:3980-4017` calls
`Print::export_gcode`, and `PrintBase.cpp:81-121` treats a destination that is
a directory as a directory container: it runs the `filename_format` template,
appends the rendered filename, and supplies the default `.gcode` extension.
Template errors are thrown before any file is opened.

`GCode.cpp:2901-2909` removes an existing final G-code path, derives its
parent directory, and when that parent is absent performs one non-recursive
`boost::filesystem::create_directory(folder)` call. A successful creation logs

    [WARNING]: the parent path <parent> is not there, create it!

`GCode.cpp:2911-2937` then stages the output at the literal destination path
plus `.tmp`. Failure to open that temporary file logs

    G-code export to <path> failed.
    Cannot open the file for writing.

and throws the same text with a trailing newline; the log record carries an
additional newline because the stream inserts one after the already terminated
message. A missing grandparent surfaces the `create_directory` filesystem
exception text, for example
`boost::filesystem::create_directory: No such file or directory [system:2]:
"missing/out"`. The staging open does not create intermediate directories.

`GCode.cpp:3084-3101` renames the completed temporary file to the destination.
A rename error throws

    Failed to rename the output G-code file from <tmp> to <path>.
    Error: <system message>
    Is <tmp> locked?

with a trailing newline and leaves the temporary file in place. The open
failure path removes no existing blocker at the destination.

After `export_gcode` returns, `OrcaSlicer.cpp:7196-7205` checks the processor's
`gcode_check_result.error_code` for printable-area bits and logs the
`plate <n>: found gcode in unprintable area of ...` record before recording
`CLI_GCODE_PATH_IN_UNPRINTABLE_AREA` (`-102`, shell status 154). Nothing is
logged or reported as `-102` when the write stage throws first.
`OrcaSlicer.cpp:7274-7285` catches write-stage exceptions, logs
`found slicing or export error for partplate <n>` once, prints the exception
text to stderr, records `CLI_SLICING_ERROR` (`-100`, shell status 156), and
exits. `OrcaSlicer.cpp:535-586` writes `result.json` under the output
directory; when that directory tree does not exist the report write failure
is ignored, leaving no report file.

## Ares boundary

`crates/ares-core/src/project_slice/gcode_emit/processor.rs:257-267` computes
the printable-area and printed-mass bits, and
`crates/ares-core/src/project_slice/gcode_emit/retained_output.rs:6-21`
returns `SliceError::ToolpathOutsidePrintableArea` carrying the complete
G-code, error code, plate number, layer height, wall loops, and sparse infill
density.

The CLI write stage already exists in
`crates/ares-cli/src/gcode_file_sink.rs`: `prepare_parent` implements the
single parent creation and warning, `open_plate` implements the directory
filename overlay, default extension, `.tmp` path, stale cleanup, and open
failure message, and `AtomicFileSink` stages and renames the output. The
successful-slice path reaches this sink through `direct_project.rs`,
`slice_plates.rs`, and the loose G-code helpers.

On `ToolpathOutsidePrintableArea`, however,
`crates/ares-cli/src/failure/mapping.rs:341-370` bypasses the sink and calls
`fs::write(output, gcode)` directly. `diagnostics.rs:119-132` creates the
parent and logs the gcode-check record before that write; and a direct write
error becomes the legacy `Error: ...` exit status 1 instead of the native
`-100` family. The selected route enters through
`failure/slicing.rs:160-196`, the direct-STL route through
`direct_stl/plates.rs:78-125`, and all-plates through `slice_plates.rs` and
`failure/slicing.rs:256-268`. The directory filename template is rendered in
the core `gcode_emit/orchestration.rs:197-199` into a `OnceCell` owned by the
selected saved and direct-saved-project adapters, but the direct-STL adapter
does not install that overlay for a directory destination.

## Included behavior

- Publish retained `ToolpathOutsidePrintableArea` G-code through the existing
  atomic write stage for selected saved-project slicing, combined single-plate
  saved export, direct-STL slicing, and all-plates slicing when an output
  directory is present.
- Resolve the directory destination filename from the already-rendered
  `filename_format` result before parent creation or `.tmp` opening. A
  template error is reported as a `-100` slicing failure with the template
  text on stderr, one catch log line, the existing directory unchanged, and
  the report in the existing output directory.
- Create at most one missing immediate parent and log the parent warning only
  when that creation succeeds. A missing grandparent reports the
  `boost::filesystem::create_directory` text, logs the single catch line, and
  leaves no directory or report behind.
- Open the literal `<destination>.tmp` path, preserve an existing temporary
  blocker, and report an open failure with the Native two-line message logged
  before the single catch line, a `-100` report in the existing output
  directory, and shell status 156.
- On rename failure, report the Native rename message and leave the staged
  temporary file in place.
- Only after the staged rename succeeds, emit the printable-area gcode-check
  log record and the `-102` report and shell status 154. The retained G-code
  and report replace stale readable output as before.
- Convert every write-stage failure into the `-100` slicing family using the
  original Toolpath plate number, layer height, wall loops, and sparse infill
  density. The stderr is the write-stage exception text, stdout is
  `run found error, return -100, exit...`, and the catch log line appears
  exactly once.
- Keep the no-`--outputdir` retained behavior report-only: no plate G-code is
  written, the gcode-check record is logged, and the `-102` report is emitted
  in the working directory.

## Deferred behavior

- Write-stage obstacles on the Ares-only `slice` subcommand legacy path were
  already outside the retained failure scope and remain unchanged.
- Output directory creation and retained publication for non-G-code artifacts
  such as statistics sidecars and 3MF archives.
- Platform-specific rename error wording outside the POSIX environments
  covered by the parity lanes.

## Verification

Add failing-first live Native/Ares comparisons for the printed-mass saved
witness and the circular printable-area sibling across the blocked `.tmp` file,
missing-grandparent output directory, and destination-directory cases. Cover
the direct-STL printed-mass sibling as well, including its valid directory
filename template. Assert exit status, standard streams, working-directory
inventory, exact log bytes, normalized `result.json`, and absence of a final
G-code file or report where Native omits them. Keep the existing successful
slice obstacle controls, retained absent/existing output controls, and
no-outputdir controls green in both official and seeded lanes.
