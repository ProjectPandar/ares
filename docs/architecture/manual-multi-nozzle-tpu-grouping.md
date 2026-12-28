# Manual multi-nozzle TPU grouping

## Upstream boundary

`ToolOrdering::get_recommended_filament_maps` (`ToolOrdering.cpp:1752-1872`)
dispatches grouping by nozzle count and filament-map mode. With multiple
nozzles configured (`extruder_max_nozzle_count > 1`) and `filament_map_mode ==
Manual`, the manual multi-nozzle branch at `:1824-1829` runs
`calc_filament_group_for_manual_multi_nozzle` and returns a
`LayeredNozzleGroupResult` from the nozzle inventory (`:1855-1872`). The
dedicated TPU split in the `else` arm (`:1845-1854`) applies only when
`!has_multiple_nozzle`, i.e. single-nozzle-per-extruder machines. TPU on a
multi-nozzle machine therefore uses the same engine/manual grouping path as
other filaments.

The grouping result is published to the print and its used logical nozzles are
serialized into `Metadata/slice_info.config` (`bbs_3mf.cpp:787-795,8945-8966`,
`MultiNozzleUtils.cpp:264-293`). A manual multi-nozzle TPU print must not lose
that result merely because its filament type is TPU.

## Ares destination

`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/mod.rs`
owns the static grouping scope decision (`check_scope`) and feeds
`tool_ordering/recommend/group_pass.rs` (`publish_maps`) and
`archive/slice_info.rs::used_nozzles`.

The TPU single-extruder split guard must exclude the manual multi-nozzle mode
together with the automatic multi-nozzle modes. Without that exclusion,
`automatic` is false, `apply_automatic` never runs the manual multi-nozzle
solver, `published_maps`/`nozzle_groups` stay absent, and `used_nozzles` emits
no `<nozzle>` records even though the manual distribution is valid.

Included: the Manual multi-nozzle dispatch gate and the resulting published
grouping/nozzle records. Deferred: single-nozzle TPU split behavior, dynamic
bytecode selection, and the `Nozzle Manual` solver (`manual_nozzle.rs`), which
already has its own path.
