# Manual tool-change accounting

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) emits
`; MANUAL_TOOL_CHANGE T<n>` instead of a generated tool-selection command when
`manual_filament_change` is enabled (`GCodeWriter.cpp:793–830`). On the first
multi-filament call, `GCode::set_extruder` also skips the change template, even
if the template would normally select a tool (`GCode.cpp:11058–11065,
11344–11358`). Ares already emits the comment and skips that invocation.

`GCodeProcessor.cpp:3702–3704,4236,4580–4598` reads the applied option and
passes the `T<n>` payload of the reserved comment to the normal tool parser.
This is a selection for timing, moves and filament attribution, not an
instruction to firmware. In the towerless K3M case the startup comment
initializes the first filament before any extrusion. Ignoring the comment
leaves the processor to initialize its selection at a later executable `T`.

## Implementation boundary

Recognize the exact `; MANUAL_TOOL_CHANGE ` prefix on a standalone comment in
the first processor pass. Only when the applied printer option is true, pass
its `T` payload to the existing tool selector. Keep the original G-code line,
line identity and comment accounting; use the same selection, timing and
material paths as ordinary `T` commands. Do not rewrite the line, add another
thermal or timing model, or change the writer, firmware commands or export
comparator. Leave inline comments and near-miss prefixes alone. With manual
mode off, a syntactically valid authored tag remains just a comment.

## Verification

Derive three runtime projects from the tracked towerless K3M fixture. Compare
ordered whole G-code from live Native, Ares API and Ares CLI. Check that the
manual-on project emits an initial `T0` comment and suppresses the first change
macro, but retains later expansions. The manual-off project retains the first
macro; the gate control adds a standalone authored tag with manual mode off.
Do not include the independent X1C first-model-approach Z discrepancy in this
change.
