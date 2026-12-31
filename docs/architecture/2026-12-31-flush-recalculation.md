# Flushing volume recalculations in OrcaSlicer 2.5.5

Every call to `Sidebar::auto_calc_flushing_volumes` (`Plater.cpp:7004-7035`) in the GUI, with the condition and
scope it runs under. A negative filament index means every slot; a negative extruder index means every nozzle.
The recalculated values are written to the project's `flush_volumes_matrix`; the multiplier is not touched.

| Trigger | Original source | Condition and scope |
| --- | --- | --- |
| Filament preset pick, support state changed | `Plater.cpp:13011`, `:13036-13038` (`Plater::priv::on_select_preset`) | `is_support_filament(idx)` before the pick differs from after it, and `auto_calculate_flush == "all"`; recalcs slot `idx` |
| Filament preset pick, every pick | `Plater.cpp:13178-13180` (`Plater::priv::on_select_preset`) | `preset_type == Preset::TYPE_FILAMENT` and `auto_calculate_flush == "all"`; recalcs slot `idx` |
| Printer preset pick | `Plater.cpp:13067`, `:13077-13078` (`Plater::priv::on_select_preset`) | the edited printer's name differs from the selected printer preset and `auto_calculate_flush == "all"`; recalcs all slots |
| Filament colour changed | `Plater.cpp:14124-14135` (`Plater::priv::on_filament_color_changed`) | `auto_calculate_flush != "disabled"`; recalcs slot `modify_id` |
| AMS synchronisation, new slot | `Plater.cpp:6469-6471` (`Sidebar::sync_ams_list`) | `i >= color_before_sync.size()`; recalcs slot `i` unconditionally (first branch of the else-if chain) |
| AMS synchronisation, colour changed | `Plater.cpp:6473-6474` (`Sidebar::sync_ams_list`) | slot colour differs from before the sync and `auto_calculate_flush != "disabled"`; recalcs slot `i` (else-if after the new-slot branch) |
| AMS synchronisation, support state changed | `Plater.cpp:6476-6477` (`Sidebar::sync_ams_list`) | `is_support_filament(i)` differs from before the sync and `auto_calculate_flush == "all"`; recalcs slot `i` (else-if after the colour branch) |
| Physical slot added | `Plater.cpp:6045` (`Sidebar::add_custom_filament`) | unconditional; recalcs the inserted slot `insert_pos` |
| Physical slots through `extruders_count` | `Tab.cpp:2574-2595` (`Tab::on_value_change`) | loops `Sidebar::add_custom_filament` and `Sidebar::delete_filament`, so an added tool gets the slot-added call and a removed one gets none |
| Slot deleted | `Plater.cpp:5855-5920` (`Sidebar::delete_filament`) | no `auto_calc_flushing_volumes` call; `update_num_filaments` / `on_filaments_delete` resize and compact the matrix |
| Printer option `long_retractions_when_cut` | `Tab.cpp:2546-2557` (`Tab::on_value_change`) | `opt_key_without_idx == "long_retractions_when_cut"` and `auto_calculate_flush == "all"`; recalcs all slots, for both switching on and off |
| Filament option `filament_long_retractions_when_cut` | `Tab.cpp:2559-2571` (`Tab::on_value_change`) | the Setting Overrides row has the field id `filament_long_retractions_when_cut#0`, so `opt_key == "filament_long_retractions_when_cut"` never matches: no warning and no recalculation (measured in the 2.5.5 window: `flush_volumes_matrix` stays `0/100/100/0`) |
| Nozzle flow type (`nozzle_volume_type`) | `Tab.cpp:2604-2610` (`Tab::on_value_change`) | `opt_key` contains `nozzle_volume_type` and `auto_calculate_flush == "all"`; recalcs every slot for the extruder in the key |
| Plugin host filament assignment | `plugin/host/PluginHostPresets.cpp:519-532` | support state changed and `auto_calculate_flush == "all"`; recalcs the assigned slot (mirrors the support branch; it does not call the every-pick recalculation) |

The AMS loop (`Plater.cpp:6469-6478`) is one else-if chain per slot: a new slot is recalculated even with the
preference disabled, a changed colour at `"color change"` or `"all"`, and a changed support state only at `"all"`.
The loop runs for both the full synchronisation and "sync colour only".

Measured in the real 2.5.5 window with `flush100.3mf` (X1C, two PLA Basic, matrix `0/100/100/0`):
toggling the printer option `long_retractions_when_cut` on shows the warning and changes the matrix to
`0/383/247/0`; toggling the filament option `filament_long_retractions_when_cut` off and on shows no
warning and leaves the matrix `0/100/100/0`; changing the first slot's colour from `#CF3020` to `#00B1B7`
changes the matrix to `0/141/197/0`.
