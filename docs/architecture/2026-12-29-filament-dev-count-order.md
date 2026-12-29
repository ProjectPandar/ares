# Filament device option counts follow the sorted option set

Every `file:line` is at OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

`filament_dev_options` is a `std::set<std::string>` (`PrintConfig.cpp:10331-10340`), so
`store_filament_dev_value_counts` (`PresetBundle.cpp:132-148`) and
`set_filament_dev_options` (`PrintConfig.cpp:11481-11510`) iterate the keys in sorted order.
The GUI's saved project config therefore lists `filament_dev_value_count` entries sorted by
option key. Ares keeps the same order in `options`/`profiles/project_refresh/filament_dev.rs`.
