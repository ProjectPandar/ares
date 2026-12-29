# Nullable filament keys after slot edits

A nullable extruder-override option differs by where its key is missing:

- In a project config without an installed vendor preset it keeps
  `FullPrintConfig::defaults()`, so `filament_retract_length_nc` is `10`
  (`Plater.cpp:9463-9465`, `PresetBundle.cpp:5535-5536`).
- With the vendor's system presets installed, a filament preset inherits the
  default filament preset, whose nullable override keys `PresetBundle.cpp:508-518`
  sets to `nil`. `is_filament_extruder_override_key` (`PrintConfig.cpp:130-139`)
  includes `filament_retract_length_nc`.

The 2.5.5 window (`--orca 2.5.5`, commit
`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) was run eight times on
`painted-split-beam-on.3mf`: save unchanged, add a slot, delete slot 2, and pick
slot 2's filament, each with the Creality system presets installed and without
them. Without Creality the saved project keeps `filament_retract_length_nc` as
`10` (two slots, three after add, one after delete) and the G-code header emits
`; filament_retract_length_nc = 10,...`. With Creality installed the same four
edits save `nil` and the all-nil option is omitted from the G-code header
(`GCode.cpp:8305-8370`). The pick `Generic PETG @Creality` is only available in
the installed setup; without it the same menu action selects the project's
other PLA preset, so `filament_flow_ratio` stays `0.98,0.98`, while with
Creality it is `0.98,0.95`. The witness runs are
`w24-687-255-{plain,creality}-{unchanged,add,delete2,combo}` under
`~/ares-evidence/w36/todo668/`.

Unchanged Ares on `w24/todo687-witness-255-1229` (`b21f1bcbd6`) matches all eight
rows: the same session route through `import_three_mf`,
`from_import_with_presets`, `edit_filament_slots`, `save_project_with_profiles`,
`slice_plater_with_profiles` and its G-code header agree with the window in both
catalog setups. No core code change is needed. The earlier finding compared two
different setups: its first window runs used the template without Creality
installed and the corrected witness used installed Creality, so the apparent
`10` versus `nil` difference was the installation difference above. The single
regression test is `plater_filament_slot_keys` (one test covering all four
actions in both setups, with saved keys and G-code header assertions).
