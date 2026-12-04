# Effective settings fixtures

These inputs reuse the synthetic rectangular-prism geometry and flattened stock
settings from [`sliced-shared-mesh/owner-reuse.3mf`](../sliced-shared-mesh/owner-reuse.3mf).
The presets are `Creality K1 (0.4 nozzle)`, `0.20mm Standard @Creality K1 (0.4 nozzle)`,
and `Generic PLA HF @Creality` from OrcaSlicer 2.5.0. No slicer output is used as
an expected result.

Every member except `Metadata/project_settings.config` is unchanged from the
source archive. `spiral-stock.3mf` also keeps the source settings unchanged.
The other fixtures update the following settings before packing the same members:

- `spiral-with-wall-and-infill.3mf`: set `wall_loops` to `3`, `alternate_extra_wall`
  to `1`, `top_shell_layers` to `4`, `sparse_infill_density` to `25%`, and
  `resolution` to `0.0001`, leaving `spiral_mode` enabled.
- `legacy-extruder.3mf`: set `extruder` to `2` and set the sparse infill, outer
  wall, inner wall, internal solid infill, top surface, and bottom surface
  filament IDs to `0`. Set all 19 `filament_extruder_override_keys` in OrcaSlicer's
  `PrintConfig.cpp` to `["nil"]` to isolate the legacy extruder rule. The stock
  spiral input checks missing override slots; the non-spiral input checks
  preservation of explicit nils.
- `non-spiral.3mf`: set `spiral_mode` and `enable_long_retraction_when_cut` to `0`,
  `retract_when_changing_layer` to `["0"]`, and `filament_retract_when_changing_layer`,
  `filament_long_retractions_when_cut`, and `filament_retraction_distances_when_cut`
  to `["nil"]`.
