# Plain and Prusa 3MF Unsliced Export Per-Slot Filament Merging

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:3555-3792` (`CLI::run` filament loop): overlays each loaded filament slot onto `m_print_config` using `ConfigOptionVectorBase::set_with_restore_2` (`Config.hpp:542-581`) for options in `filament_options_with_variant` and `ConfigOptionVectorBase::set_at(opt_vec_src, filament_index - 1, 0)` (`Config.hpp:451-472`) for non-variant filament vector options, then rebuilds flush palette/matrix (`OrcaSlicer.cpp:3849-4023`).

## Rust Destination Boundary

- `crates/ares-core/src/profiles/load_settings.rs`: `export_settings`
- `crates/ares-core/src/profiles/catalog/compose.rs`: `compose_with_slots` (strictly `<= 400` LOC)
- `crates/ares-core/src/profiles/catalog/cli_slots.rs`: dense per-slot non-variant `set_at` and variant vector merge helper (`merge_dense_filaments` / `merge_dense_variants`)
- `crates/ares-core/src/project/export/project_settings.rs`: `write` (flush palette/matrix preparation for multi-filament plain/Prusa `.3mf` exports)

## Included

- Route `load_settings::export_settings` through `compose_cli_stl` (handling both dense and sparse `--load-filaments` slots) instead of `catalog.compose` with raw `raw.extend` across filaments.
- Merge dense CLI filament slots per index via `Config.hpp:451-472` (`set_at(src, slot, 0)`) for non-variant filament options and `merge_dense_variants` (`Config.hpp:542-581`) for variant filament options, so:
  - 1-filament exports truncate multi-element variant vectors (such as `slow_down_min_speed: ["20", "20"]`) to the active slot's declared variant width (`["20"]`), and
  - Multi-filament exports (`PLA;PETG`) preserve every slot's distinct `filament_type`, `nozzle_temperature`, `slow_down_min_speed`, and `flush_volumes_matrix` without clobbering earlier slots.

## Deferred

- Saved BBS `.3mf` embedded-project filament overlay (`project/domain/profile_input/overlay*.rs`), which follows its own saved-project merge boundary.
