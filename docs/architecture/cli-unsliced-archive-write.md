# Publish an unsliced 3MF through the archive writer

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
records the export request in `src/OrcaSlicer.cpp` lines 6423–6425. Lines
7369–7371 prefix the archive name with the output directory when supplied.
Lines 8081–8086 and 8400–8411 call the same project writer for sliced and
unsliced exports.

In `src/libslic3r/Format/bbs_3mf.cpp` lines 6343–6355 the exporter removes
a stale temporary entry, writes the package to `<name>.tmp` and renames it.
An inaccessible temporary file stops the export at lines 6449–6452. A
failed rename removes the staged package. Lines 9723–9736 report the
writer errors. A nonempty staging directory and its contents survive.

On failure the CLI emits `Project export to <path> failed` on stderr and
returns −13 (Linux status 243). The Linux report uses plate zero and the
accumulated project information with no completed plates. Its location
is the working directory or `--outputdir`, even when the archive name
contains a directory (`OrcaSlicer.cpp` lines 535–580, 8084–8086).

In `crates/ares-cli/src/export_3mf.rs` replace the unsliced final write with
the existing `archive::publish` and `archive::failure` calls. Only sliced
inputs can contribute a completed plate. Leave admission, core package
construction and the separate G-code and STL writers unchanged.

Exercise a blocked temporary name, final directory, nested path, missing
parent, strict mode and explicit output directory against live Native saves.
Compare both streams, status, writer errors, timed-field-normalized report,
file inventory and preservation of the blocked entries. Graphics startup
messages and storage exhaustion are outside this change.
