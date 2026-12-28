# Empty plate filament map falls back for manual validation

In manual map mode Native validates each plate against
`PartPlate::get_real_filament_maps` (`PartPlate.cpp:385-395`). A plate whose
`filament_maps` metadata parses to an empty list has no own map, so the lookup
falls back to the project's `filament_map` value. The manual-mode checks in
`OrcaSlicer.cpp:6888-6907` therefore validate the fallback map against the
plate's used filaments and printable masks, and `OrcaSlicer.cpp:6973-6980`
then pads the empty plate value with `1` entries for the actual slice config.

Ares applied an empty `filament_maps` plate value directly over the project
settings and rejected every used slot missing from that empty map with exit
188 (`CLI_FILAMENTS_NOT_SUPPORTED_BY_EXTRUDER`). The original instead accepts
the plate when the fallback project map is printable and then slices with the
padded map. The fix keeps the raw project `filament_map` as the validation map
only when the effective plate map is empty; the slice config still comes from
the empty plate value and is padded with `1` entries as before.
