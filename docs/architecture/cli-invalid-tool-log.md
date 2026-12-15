# Invalid tool commands in saved project G-code

## Native behavior

OrcaSlicer 2.5.0 sends each generated command to the processor during export
(`libslic3r/GCode.cpp:3128–3138,9112–9119`). The parent directory is ready
before this step. Template failures surface afterward (`GCode.cpp:2904–2916,
2963–2968` and `OrcaSlicer.cpp:7282–7287`).

`GCodeProcessor::process_buffer` dispatches both cases of the T prefix
(`libslic3r/GCode/GCodeProcessor.cpp:2892,2903–2920,3945–3951,4191–4219`).
`process_T` uses the command token with an optional H argument passed separately
(lines 7065–7075). A reserved manual change passes the whole substring beginning
with T when manual filament changes are enabled (4592–4598).

Lines 7116–7149 parse an unsigned decimal prefix after T. A missing number
returns immediately. Overflow leaves the initial ID of zero. For IDs up to 254,
an ID at or above the filament diameter count (3126–3137,3448) emits one error
and leaves the active filament unchanged. Higher IDs also report an error except
for Marlin's 255, 1000, 1001, 1100, 65279 and 65535 and the RepRap unsigned
representation of minus one. Preserve spelling, order and repetitions. A T
parameter on a temperature command does not select a tool.

## Rust boundary

Use the existing `ares-core` processor in `project_slice/gcode_emit/processor/filament_change.rs`. Distinguish invalid IDs from commands that select no new
filament. Report the original command through a slice-local callback in the
existing estimation pass. On template failure check the generated commands
before returning the error, since that path skips normal processing. Leave
filament state, time estimates, G-code, warnings and reports unchanged.

The saved project CLI adapter prepares the G-code parent through the existing
export helper and writes `Invalid T command (T1).` for an out-of-range T1
through `DiagnosticLog::error`. Respect the selected file and verbosity.
Limit this change to saved project slicing and sliced project export. Other
processor diagnostics, M1020, indirect firmware-specific tool changes, raw
model import and GUI behavior are outside this slice.

## Verification

Generate live Native saves with machine start scripts. Compare one and two
filaments, repeated and malformed tokens, optional nozzle IDs, firmware
exceptions, manual changes, two plates, redirected and muted output, and a
later invalid template. Check complete logs and file membership, terminal
streams, exit, stable report and ordered G-code. For sliced 3MF export check
the processor record before headless thumbnail diagnostics.
