# Nullable filament keys after slot edits

OrcaSlicer's default filament preset nils nullable extruder-override keys
(`PresetBundle.cpp:508-518`), but a project's embedded presets are loaded over the
print configuration defaults and `full_fff_config` starts from
`FullPrintConfig::defaults()` (`PresetBundle.cpp:5535-5536`). Consequently a
nullable filament option that is missing from the project's stored configuration
takes its `PrintConfigDef` default when a slot is added, deleted or repointed:
`filament_retract_length_nc` is `10`, `filament_ramming_volumetric_speed_nc` is
`-1`, and options whose definition is nil-by-default stay `nil`.

`project_refresh::keys::default_value` forced every nullable filament override key
to `nil`, including options with a real default. Preset materialization used that
value for missing keys; the next slot edit then copied the nil list into every
slot and the saved project lost the default (`; filament_retract_length_nc = 10`
before, absent after). `default_value` now follows the option definition:
`default_is_nil` produces `nil`, otherwise `default_wire_value` is used. This
restores the original values for all nullable per-filament keys when materializing
a preset and when adding, deleting or changing the preset of a slot.

The regression test drives the project import and profile save route the browser
uses: it loads `painted-split-beam-on.3mf` with the Creality catalog, adds a slot,
saves with the same profiles, and compares all 39 nullable per-filament keys
against the original 2.5.0 window save; it repeats the check after deleting a slot
and after changing a slot's filament preset.
