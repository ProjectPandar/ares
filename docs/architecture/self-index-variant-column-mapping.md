# Filament self-index column mapping

## Upstream behavior

A project stores `filament_self_index` as the owner of every expanded filament
variant column. During project refresh the grouping pass walks the stored
indices from left to right (`OrcaSlicer.cpp:3516-3560`): a group opens and
records its start offset only when the index increases past the running
filament; any other entry, including a decrease, extends the current group.
The start offsets of later groups are then shifted by the difference between
the refreshed and old variant counts (`OrcaSlicer.cpp:3778-3783`).

`DynamicPrintConfig::update_values_to_printer_extruders_for_multiple_filaments`
(`PrintConfig.cpp:11855-12045`) resolves each logical filament's source column
through `get_index_for_extruder` and `filament_self_index`, and gathers every
key in the filament-variant key set through those indices - including
`filament_extruder_variant` itself (`PrintConfig.cpp:11902-11994`). On a miss
the multiple-filaments overload rescans `filament_self_index` for the
requested id; an out-of-range source column keeps the first value. The same
indices select temperatures, retraction lengths and every other per-variant
filament option before `Print::apply` copies the result into `m_config`
(`Print.cpp:4715-4772`).

## Ares correction

The project-refresh variant grouping must keep the original start offsets
for descending `filament_self_index` layouts and shift later starts by each
slot's new-minus-old variant count, rather than deriving a fresh sequential
start for every slot. Column gathering and the variant-list remap then follow
the same indices, so `filament_extruder_variant`, temperatures, retraction and
other per-variant options all stay aligned with the original.

## Witnesses

`tests/parity/per-head-retraction-column/x2d_pla_direct_nozzle_slot.3mf`
with `filament_self_index=["2","1"]`: the original reports the second
materialized `filament_extruder_variant` as `Direct Drive E3D High Flow`; the
old refresh path produced a different variant layout. Controls cover
`["1","2"]`, doubled `["1","1"]` and out-of-range `["3","1"]`, and verify the
temperature and retraction header values in the same runs.
