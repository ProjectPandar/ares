# Preset refresh base only when a refresh is retained

`project/domain/profile_input/three_mf.rs::refresh_base` builds the base map used by
`ProjectPresetRefresh::retained` (`update_full_config`, `OrcaSlicer.cpp:3243-3256,
3393-3406`): embedded settings overlaid with the selected profile's non-filament,
non-dynamic keys. That clone/overlay is only needed when `retained_refresh` is
`Some`; with no retained refresh the merge base is the embedded raw settings
directly. The helper is moved into the `Some(refresh)` match arm so no-refresh loads
do not clone every setting.

`plater/arrange_job/cli/assembly_list.rs::assembly_list_tower` uses the plate's own
footprint and stored tower position (`Towers::polygon((plate, plate), ...)`), then
assigns the tower item to that plate index; the stale "works on bed zero" comment
is removed.
