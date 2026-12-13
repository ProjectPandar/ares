# Plate tool changes after a filament Delete

`x1c-cube-tool-change-to-3.3mf` is the three-filament X1C cube (`#0086D6`, `#F4EE2A`, `#96A53B`) with one
`ToolChange` to filament 3 at 4 mm on plate 1, in `MultiAsSingle` mode. It was made in two steps:

1. Start from `tests/parity/mixed-filament-runtime/physical-control.3mf` with `filament_colour` set to the three
   colours, as `web/e2e/mixedFilamentProject.ts` builds it. Add `Metadata/custom_gcode_per_layer.xml` with
   `<layer top_z="4" type="2" extruder="3" color="#96A53B" extra=""/>` and `<mode value="MultiAsSingle"/>` in
   plate 1.
2. Resave that file with Native OrcaSlicer `--export-3mf` (official, v2.5.0). The resave keeps the tick on
   filament 3, so the committed input is written by Native.

`x1c-cube-tool-change-after-delete-2-gui.3mf` is the Native GUI save after opening that file and choosing
Delete in slot 2's actions menu. Its tick is on filament 2: upstream renumbers the ticks once
(`Plater.cpp:21504-21519`). The web test only checks that the browser's save holds the same tick. The GUI save
also recomposes its config from the GUI's own presets, so its G-code is not the oracle. The oracle is Native CLI
on the browser's save. Native outputs are not committed.

The Native CLI header carries four lines the browser does not print: `compatible_machine_expression_group`,
`compatible_process_expression_group`, `different_settings_to_system` and `inherits_group`, each with only empty
entries. They come from the CLI creating the groups for a config without them (`OrcaSlicer.cpp:3202-3205`), not
from the fix; the browser save does not store them. The test drops them with `withoutCliGroups`.
