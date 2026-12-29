# Filament device option counts follow the sorted option set

Every `file:line` is at OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

`filament_dev_options` is a `std::set<std::string>` (`PrintConfig.cpp:10331-10340`), so
`store_filament_dev_value_counts` (`PresetBundle.cpp:132-148`) and
`set_filament_dev_options` (`PrintConfig.cpp:11481-11510`) iterate the keys in sorted order.
The GUI's saved project config therefore lists `filament_dev_value_count` entries sorted by
option key. Ares keeps the same order in `options`/`profiles/project_refresh/filament_dev.rs`.

`full_fff_config` takes the single-filament branch when `num_filaments <= 1`
(`PresetBundle.cpp:5930-5950`): it copies the edited filament config without
filling the device option defaults or calling `store_filament_dev_value_counts`.
A single-filament GUI save therefore has no `filament_dev_value_count` entry
unless the project already stored one.
