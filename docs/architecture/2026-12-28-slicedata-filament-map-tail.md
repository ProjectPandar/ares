# Slicedata filament map tail preservation

## Cause

`OrcaSlicer.cpp:6973-6980` normalizes the overlaid `filament_map` before
`Print::apply`: a map shorter than the filament count is grown with `1`, and a
single-extruder printer resets only entries `0..filament_count` to `1`. The
tail of an overlong map is retained. `PrintConfig.cpp:11860-11871,11937-11939`
then sizes the per-filament option vectors from `filament_maps.size()`, so an
overlong plate map (`filament_maps = "1 1"` on a one-filament project) leaves
the region `filament_ironing_*` vectors at length two and changes the region
config hash.

Ares `options/project_variants.rs::normalize_cli_filament_map` truncated the
map to the filament count before resetting the single-head entries. On
`filament-map-length/x1c-cube-too-long.3mf` every layer region exported a
different `config_hash` and the per-filament vectors were sized to one instead
of two.

## Decision

Keep the map's tail: grow only when shorter than the filament count, and reset
only entries `0..filament_count` when a single extruder is active. G-code
headers, 3MF export, and flush table values stay as before; the slicedata
region config hash and per-filament vector lengths match the original.
