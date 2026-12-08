# During-print exhaust command placement

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) emits the generated During-print exhaust command at `GCode.cpp:4468–4485`, after the BBL filament-start block (`:4431–4461`) and first-layer temperature handling (`:4464`), and before the general writer preamble (`:4491`). When filtration is supported, it iterates `m_writer.extruders()`, requires `activate_air_filtration` and `activate_air_filtration_during_print` for each candidate, takes the maximum eligible `during_print_exhaust_fan_speed`, and emits `M106 P3` when an eligible writer extruder exists. This slice ports placement only; Slice 1 owns the template PWM vector, and the existing Ares helper owns the capability, gate, maximum, zero-speed, and PWM semantics.

Ares currently invokes `exhaust_fan::append_print_start` from `gcode_emit/machine.rs:302`, before the BBL initial filament-start path in `layer_gcode/startup.rs:40–50` and before its `;VT` marker and first-layer startup sequence. Move that invocation to the startup boundary corresponding to `GCode.cpp:4464–4491`: after the BBL filament-start and first-layer temperature output, before `append_flavor_preamble`. Do not inspect or special-case the stock filament macro. Non-BBL startup ordering must remain unchanged unless the existing shared boundary requires it.

## Test matrix

Use the two-slot X1C Type1 fixture `tests/parity/bbl-type1-tower/enabled.3mf`, retaining the stock filament-start macro and tower. Four public whole-file tests derive projects by changing only filtration settings:

- `active-37`: T0 master and during-print enabled, speeds `[37,70]`; Native generated command is `M106 P3 S94`.
- `active-max`: T0 and T1 masters enabled, speeds `[37,70]`; Native generated command is `M106 P3 S178`, exercising the maximum over eligible writer extruders.
- `master-off-high`: T0 enabled and T1 disabled for master and during-print, speeds `[37,70]`; Native remains `M106 P3 S94`, proving the ineligible high slot is excluded.
- `off`: both masters disabled; no generated or macro-authored exhaust command and the complete output remains the control.

Each test must run Native first and compare the complete ordered Native/API/CLI stream in Official and Seeded. Active tests should verify the Native command follows the stock filament-start output and `;VT0`; this is an observation of the pinned upstream stream, not a macro-specific production predicate. Keep generator and vendor timestamp normalization unchanged. No output constants or committed Native G-code are allowed.

Deferred: completion exhaust placement, chamber controls, the Slice 1 derived template vector, changes to maximum selection, writer membership, PWM conversion, or any special handling for a particular filament macro.
