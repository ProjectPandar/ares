# Nullable filament keys after slot edits

A nullable extruder-override option differs by where its key is missing:

- In the project config it takes `FullPrintConfig::defaults()`, so
  `filament_retract_length_nc` is `10` (`Plater.cpp:9463-9465`,
  `PresetBundle.cpp:5535-5536`).
- In a system or user filament preset it takes the default filament preset,
  whose nullable override keys `PresetBundle.cpp:508-518` sets to `nil`.
  `is_filament_extruder_override_key` (`PrintConfig.cpp:130-139`) includes
  `filament_retract_length_nc`.

A loop over all 859 `option_definitions()` rows checked every definition rather
than hand-picking the key: among the 24 `is_filament_extruder_override_key` keys,
`filament_retract_length_nc` is the only one whose `default_is_nil` is false and
whose `default_wire_value` (`"10"`) differs from `nil`. The other 23 are either
nil by default or non-override options keep their definition defaults.

`project_refresh::keys::default_value` now retains `nil` for every filament
extruder-override key (and definition-nil options); `definition_default` is used
only when completing project config (`project_selection::config::project_value`
and the project refresh base), while system/user default presets stay nil.
`preset::collection::materialize` refreshes non-dirty values from the system base
only when `different_settings_to_system` actually names a difference
(`Preset.cpp:1106-1113`), so a sparse project config keeps its FullPrintConfig
default `10` instead of turning nil. Adding or deleting a slot preserves that
project base; picking a system preset that does not name the key supplies nil.

The regression test drives the browser import/profile-save and slice routes: it
loads `painted-split-beam-on.3mf` with the Creality catalog, adds a slot, deletes
slot 2, changes a BBL slot, and changes the painted project's slot 2 to
`Generic PETG @Creality`; expected tables are the original 2.5.0 window saves
(gui-probe runs w24-687-save, w24-687-delete2, w24-687-b4save) and the new
w24-687-wit14 witness. The tables live in
`plater_filament_slot_keys_expected.rs` to keep the test file under 400 lines.

## Window witness discrepancy

With Creality system presets installed before opening the fixture, the 2.5.0
window saved `filament_retract_length_nc = ["nil", "nil"]` after changing slot 2
to `Generic PETG @Creality` (`w24-687-wit14`), and saving the unchanged project
also had both nil (`w24-687-wit-unchanged`). The slice header omits the all-nil
line; `; filament_flow_ratio = 0.98,0.95` confirms slot 2. The earlier
expectation `["10", "nil"]` was not reproduced in the window under this
installation, so the test asserts the observed window result and reports the
difference.
