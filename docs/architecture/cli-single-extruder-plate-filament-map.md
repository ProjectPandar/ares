# Single-extruder plate export keeps the explicit filament map

## Decision

With `--filament-map 3 --filament-map-mode Manual` on a one-nozzle printer,
Native stores the explicit map on the plate (`part_plate->set_filament_maps`,
`OrcaSlicer.cpp:6808`) before applying the print config. The runtime print
config normalizes the map to 1 for a single extruder (`:6973-6980`), but the
post-process plate update is deliberately gated to multi-extruder printers
(`:7122-7130`). Exporting with `--slice 0 --export-3mf` therefore writes
`"filament_map": ["3"]` in `Metadata/project_settings.config` and
`filament_maps value="3"` in `Metadata/slice_info.config`.

Ares' sliced archive only carried `saved_filament_maps` from the project raw
config for saved/BBL-family inputs. For a fresh STL the explicit CLI map was
present in the applied raw config, but it was dropped, so `slice_info.config`
fell back to the normalized runtime map `1` and wrote `value="1"`.

## Ares boundary

In `project_slice/gcode_emit/archive.rs`, read the applied project raw
`filament_map` for the archive's saved/fallback plate map whenever it is
present, not only for saved or BBL-family inputs. Keep the runtime resolved
map unchanged for slicing. The project settings writer already exports the
raw map `3`.

## Verification

Parity tests run a single-nozzle preset STL input with
`--filament-map 3 --filament-map-mode Manual --slice 0 --export-3mf` and
compare `Metadata/project_settings.config` (`["3"]`) and
`Metadata/slice_info.config` (`filament_maps value="3"`) plus the archive
members.
