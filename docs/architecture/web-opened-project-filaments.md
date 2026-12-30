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

## Printer family change

`TabPrinter::on_preset_loaded` (`Tab.cpp:6509-6521`) runs when the printer tab loads a preset
whose base preset differs from `m_base_preset_name` (the printer model family). It replaces the
project's `nozzle_volume_type` with the app config types stored for the new base printer, or,
when none are stored, with the new printer's `default_nozzle_volume_type`. Opening an X2D
project that stores `["High Flow","Standard"]` while another printer family is selected therefore
slices the window with `Standard,Standard`.

The per-slot column layout is only for a one-filament project (`PresetBundle.cpp:6640-6665`):
with two or more filaments every filament gets its own config with one value per option
(`set_at(other_opt, 0, i)`, `:6695`). The new slots copy the last physical preset and the first
colour, keeping one value per slot for options without variant. `set_num_filaments`
(`PresetBundle.cpp:4565-4570`) walks back over trailing mixed slots to that last physical preset;
the opened selection's new entries therefore take the names written into `filament_settings_id`
by the growth, not the last slot's mixed preset.

## AMS counts come from the route

`OrcaSlicer.cpp:7001-7034` makes the command line replace the AMS counts of every multi-nozzle
automatic-map plate with `1#0|4#1` per nozzle, even when the project already stores counts. The
window writes the sidebar's two empty tables, `1#0|4#0;1#0|4#0`, in `PresetBundle::full_fff_config`
(`PresetBundle.cpp:6145`; `Plater.cpp:1526-1535`), including for one-nozzle printers. The browser
plater's `full_fff_config` therefore always carries the two empty tables, while the CLI plate
route writes `1#0|4#1`; the shared resolve step does not decide either. The counts feed the
filament-group capacity (`tool_ordering/filament_group/context.rs:229`), which changes the
automatic `filament_map` of a multi-colour project.

## The printer family is the base preset name

`TabPrinter::on_preset_loaded` (`Tab.cpp:6495-6521`) compares
`PresetCollection::get_preset_base(current_printer)->name` with the last base name and reads the
stored flow types by that base name (`Preset.cpp:3865-3874`: a system or default preset is its
own base, a user preset follows its inherits chain to it). X2D 0.4 to X2D 0.6 therefore resets
the project's flow types, while a user copy of X2D 0.4 opening an X2D 0.4 project does not.
The browser uses one `printerBaseName` function for selecting a printer and for opening a project.
