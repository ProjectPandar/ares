# Opened projects grow the filament list to the printer's nozzles

`GUI_App::load_current_presets` (`GUI_App.cpp:9543-9559`) grows the filament list of a FFF
printer without `single_extruder_multi_material` to `nozzle_diameter.size() + num_mixed_filaments()`
when a project opens; `PresetBundle::set_num_filaments` (`PresetBundle.cpp:4561-4611`) copies the
last physical preset and duplicates the first colour entry for the new slots. Each loaded
project-embedded filament preset is normalized by `Preset::normalize` (`Preset.cpp:531-575`):
its non-variant filament options are laid out for the printer's extruder count (or the
`filament_diameter` count on a shared-nozzle printer), so the window's `clone-single.3mf` slices
with four filaments and sixteen values of every non-variant filament option.

The browser plater open route (`select_imported_project_presets`) keeps the stored single
filament. It must grow the list with the same duplicate-last-preset rule, resize the flush
matrix as `update_multi_material_filament_presets` does, lay the modified preset's non-variant
filament options out per slot, and keep the sidebar's two empty `extruder_ams_count` tables
(`Plater.cpp:1526-1535`) instead of the command line's `1#0|4#1` values
(`OrcaSlicer.cpp:7006-7034`).
