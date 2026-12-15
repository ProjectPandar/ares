# Saved-project G-code directory diagnostic

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) selects
`<outputdir>/plate_N.gcode` after processing each requested plate
(`src/OrcaSlicer.cpp:7182–7193`). `src/libslic3r/Print.cpp:3982–3986,4016`
passes the export path to `GCode::do_export`. At `GCode.cpp:2901–2916` it
checks the immediate parent, creates one missing directory level and writes
this error record, followed by one newline, before opening the temporary file.

    [WARNING]: the parent path <parent> is not there, create it!

Use the parent path as supplied. A missing ancestor that prevents creation
produces no such record. Earlier diagnostics can create the parent through
`--logfile`. A later plate sharing the directory finds it present. A refusal
before export leaves it untouched. A placeholder failure at
`GCode.cpp:2963–2968,5040–5049` happens after creation. In that case the
record precedes the plate error at `OrcaSlicer.cpp:7282–7287` and the
directory holds the failure report without a published G-code file.

## CLI boundary

Extend the [one-level creation policy](cli-outputdir-parent-creation.md)
for positional saved-project slicing, including selected and all plates and
buffered preset replacement. Keep the decision in the CLI's G-code sink and
publication paths. Report a successful creation through the invocation's
`DiagnosticLog::error`, after any project vendor records. Release level 1
includes the message despite its literal prefix. Level 0 suppresses it.
Honor the existing default and explicit log destinations
(`PrintConfig.cpp:13160–13171`, `OrcaSlicer.cpp:1524–1538`, `utils.cpp:158–200`).

Keep core slicing, atomic file publication, input checks and the separate
`slice` subcommand unchanged. Other export actions and direct STL processing
have separate publication paths and fall outside this saved-project change.

## Verification

Use live Native CLI resaves of tracked projects in both reference lanes.
Compare the whole optional log and working-directory inventory, exits,
reports with only the elapsed times normalized and successful G-code with
only the generator line normalized. Exercise a missing and an existing
parent, fatal-only logging, redirection with spaces in the output path,
two plates sharing the directory, earlier vendor logging into the parent,
a loaded filament and a Native-saved invalid template. Retain the existing
missing-grandparent and pre-export refusal cases.
