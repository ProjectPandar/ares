# OrcaSlicer v2.5.5 release group C differences (0.1.118)

Target: OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). These
repairs close the remaining group C differences of the first complete 2.5.5
red run on the release branch.

## Empty filament lists and embedded variant columns

`OrcaSlicer.cpp:4304-4311` applies `FullPrintConfig` defaults and then calls
`ensure_filament_variant_columns(m_print_config, filament_count)`
(`PrintConfig.cpp:11467-11480`): when `filament_self_index` is `1..=N`, an
empty or short `filament_extruder_variant` vector is resized to N copies of
`Direct Drive Standard`. Ares filled that vector only on the
`with_3mf_profiles` path; the CLI slice refresh path (`preset_refresh.rs`)
skipped it, so `--slice` printed an empty variant column while
`--export-settings` printed two entries. `ensure_filament_variant_columns` now
handles both list and empty-wire raw values, and both the 3MF overlay and
preset-refresh paths call it with the embedded filament count when the CLI
selection count is zero.

An empty `nozzle_volume_type` list is accepted by v2.5.5:
`nozzle_volume_types_per_nozzle` (`OrcaSlicer.cpp:489-498`) falls back to
`default_nozzle_volume_type` or `Standard`, and `:3480-3498` sizes the result
to the nozzle count. The old refusal expectation for that key is removed.

## Plate custom G-codes after plate deletion

v2.5.5 `PartPlateList::delete_plate` calls `remap_custom_gcodes`
(`PartPlate.cpp:6800-6825,7226-7252`), re-keying `Model::plates_custom_gcodes`
by plate id, and the GUI export writes the remapped map
(`bbs_3mf.cpp:9079-9132`). The plater session already remaps; the parity test
oracle now rewrites `Metadata/custom_gcode_per_layer.xml` from the session's
map instead of leaving the pre-delete XML in the exported project.

## Color-change volume with retraction tracking

v2.5.5 `GCodeProcessor.cpp:5430` computes `volume_extruded_filament` as the
double product of the f32 filament cross-section and the f64 extruder delta.
The colour-change cache is updated from `accounted_volume`
(`:2589-2596`, `:5432-5441`): when `m_track_retracted_filament` is enabled
(SEMM, more than one filament, prime tower, Type 2 tower, filament ramming;
`:3174,3593`), that is the result of `apply_retraction_tracking`, skipped while
flushing and for moves without extruder delta. `UsedFilaments` already owns
that tracker, so it now owns `color_change_cache` and flushes it at active
`COLOR_CHANGE` tags (`:2604-2611,8304-8308`) and at EOF; `MoveRecorder` no
longer keeps a separate volume. The `semm-ramming/R1.3mf` fixture with two
colour-change tags checks the result against the native processor oracle.

## Out-of-range filament_map

v2.5.5 `PrintApply.cpp:1425-1450` maps every `filament_map` value outside
`[1, nozzle_count]` to nozzle 1 and truncates the map to the filament count;
`OrcaSlicer.cpp:6874` does the same for plate checks. `materialize_project_variants`
already performs that normalization before validation, so the earlier
`cardinality::validate` rejection of raw out-of-range values is removed. The
value is clamped to `1` before the `value - 1` consumers
(`tool_ordering/reorder.rs:34`, `wipe_tower/emit.rs:160`,
`wipe_tower/type1/{dynamic,emit,plan}.rs`, `recommend/manual_nozzle.rs:84`,
`layers/farthest.rs:72`, `brim/bed_area.rs:242`) run on the full/checkpoint
views. The parity test now compares the 2.5.5 out-of-range map against native
instead of expecting the old native SIGSEGV / Ares typed rejection.

## Interrupted configuration defaults

The two interrupted-default expectations now match v2.5.5: the invalid
`activate_air_filtration` project falls back to the default 200x200 plate whose
bed-origin-aware wipe-tower clamp (`PartPlate.cpp:4116-4135`) writes
`wipe_tower_x = -5` and `wipe_tower_y = 160` instead of the old
`44.0998`/`121.447` values.

## Loaded filaments above the embedded count

With three `--load-filaments` files against two embedded filament slots,
v2.5.5 builds `old_start_indice` from the embedded count and indexes it with
the loaded count (`OrcaSlicer.cpp:3512-3561`, ARD-0123), so Native runs away
and writes no files. Ares keeps the deterministic typed
`LoadedFilamentsExceedProject` refusal, now checked before the mixed-slot gate
so the undefined input reports the ARD-0123 refusal (exit 1, no output files).
The `mixed_first_3mf_cli` parity table no longer invokes Native for this
undefined case; it asserts the Ares typed refusal and empty output directory.
