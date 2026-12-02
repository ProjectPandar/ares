# Apply and validate IMEX plate routing

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) defines the plate selection and routing rules.

## Selected plate configuration

`src/libslic3r/Format/bbs_3mf.cpp:4668–4673` imports `imex_parallel_mode`
(including the legacy `ixex_parallel_mode` spelling) and `imex_head_filament_map`
as strings. `src/OrcaSlicer.cpp:6924–6926` overlays the selected plate on the
project/process config before applying explicit CLI settings. An absent plate
key inherits the existing config value. A present key supplies its string as
stored, including an empty string.

In `crates/ares-core/src/project/plate_config.rs`, add both keys to the existing
selected-plate overlay used by `project/domain/plate_selection.rs`. The same
applied config feeds print-object resolution and G-code template expansion.
Keep the head-filament map as a string here. Its physical-head to filament-slot
assignments are for replay-head settings.

Public CLI cases check process fallback, a conflicting plate mode, and the
applied head-map value rendered by a startup template. A stock two-colour IDEX Primary
case also checks actual T0/T1 tool selection and unqualified pressure advance.

## Routing validation

`src/libslic3r/Print.cpp:2013–2126` validates the first print object's selected
mode for IMEX printers. `IMEXHelpers.cpp:104–213,497–531` resolves the active
tool roster and checks the model's used filament slots against the effective
`physical_extruder_map` applied by `PrintApply.cpp:1468–1494`. Primary and empty
modes bypass the parallel checks. Used slots include geometry, support, layer
slider tool changes and the configured wipe tower slot as in `Print::extruders`.

Port these rules into `crates/ares-core/src/print/validate.rs` at the existing
project slice validation boundary. Preserve Orca's check order: mixed filament,
then the multicolour checks (shared physical route, absent Primary, one gantry,
missing Span on the Primary gantry, colour outside the Primary/Span tools), then
a plate whose used filaments never reach the declared Primary head. The CLI
reports the upstream diagnostic and status `-51` for each refusal.

Public CLI cases cover single-gantry multicolour, missing Span, a single model
slot on a replay head, an IQEX MC Copy colour on a replay head, and accepted
IQEX MC Copy routing through Primary and Span. Run the cases against the
official and seeded OrcaSlicer references.

## Deferred exporter behavior

- Startup bare tool-selection suppression and physical-head pressure advance from `GCode.cpp:4515,11036,11384`.
- Layer-two heater fan-out and replay-head filament lookup from `GCode.cpp:6906` and `IMEXHelpers.cpp:556`.
- Firmware-managed coordinate shift from `Print.cpp:4008,4527` and `GCode.hpp:270`.
