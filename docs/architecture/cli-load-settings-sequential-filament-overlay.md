# CLI sequential loaded-filament variant/self-index overlay

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) partitions
embedded filament variant columns from `filament_self_index` before loading
preset files:

* `src/OrcaSlicer.cpp:3512-3561` scans the old `filament_self_index` values and
  builds `old_start_indice` and `old_variant_counts`, one range per filament
  slot. The first occurrence of a higher self index starts the next slot; later
  occurrences increase that slot's variant count.
* `:3563-3570` lays per-variant options out over those old ranges. The merge
  then matches each loaded filament's `filament_extruder_variant` values
  against its old slot range (`:3637-3650`).
* `:3658-3773` applies each loaded option against the matched new-variant
  indices and old slot range with `set_with_restore_2`
  (`src/libslic3r/Config.hpp:542-581`). Unmatched new variants take their
  source value; matched positions keep the embedded slot's column.
* `:3836-3846` rebuilds `filament_self_index` from the resulting per-slot
  variant counts, repeating the one-based slot number for every variant in
  that slot.

The same partition applies when a sequential `--load-filaments` list fills
contiguous slots from slot 0. The loaded slot count does not change the need
to segment the embedded old variant ranges; it only changes how many slots
are replaced.

## Ares boundary

`compose_project_load_settings`
(`crates/ares-core/src/profiles/load_settings.rs:188-193`) records
`names.filament_indices` only when loaded slots differ from the contiguous
`0..loaded_indices.len()` prefix. A sequential load therefore leaves
`filament_indices` empty; `FilamentSlots::source`
(`crates/ares-core/src/project/domain/profile_input/overlay.rs:112-119`)
already maps those empty indices to contiguous selected slots.

The overlay currently gates the shared sparse implementation on the indices
being nonempty (`overlay.rs:140-141`). Sequential loads instead take the legacy
packed fallback:

* `crates/ares-core/src/project/domain/profile_input/overlay/variant.rs:77-108`
  concatenates every loaded raw vector and appends an embedded tail keyed only
  by the selected count.
* `variant.rs:110-148` emits `filament_self_index` from loaded slot ordinal and
  `filament_extruder_variant` widths, dropping embedded slot ownership and
  variant-count alignment.

The packed vectors and self index then disagree with the embedded slot layout.
The final variant materialization
(`crates/ares-core/src/options/project_variants.rs:89-92,221-237`) reads the
wrong columns, so loaded values repeat or stale embedded slot values survive
in the emitted config block. The existing `SparseVariants`
(`variant.rs:7-75`) already implements the upstream segmentation and
per-slot loaded overlay used by non-contiguous loads.

## Change

Use `SparseVariants` for every profile overlay that carries filament raws,
without gating on nonempty `filament_indices`:

1. Construct `SparseVariants` unconditionally in `merged_profile_raw` and use
   its `values` and `self_index` results for variant options and the rebuilt
   self index.
2. Remove the legacy packed fallback (`variant_values`,
   `filament_self_index`, and `tail_start`) so no second segmentation path
   remains.
3. Keep `FilamentSlots::source` unchanged: empty indices continue to mean the
   contiguous selected prefix, while non-contiguous indices retain their
   existing binary-search mapping. Keep the shared segment extraction and
   self-index rebuild in `variant.rs`.

When no filaments are selected, no filament key is inserted and the
`selected > 0` guard still skips self-index output. Non-sequential,
refresh, and unloaded overlays therefore retain their existing inputs and
output shape.

## Verification

Add live Native-resaved parity cases for the X1 Carbon stock machine,
process, and filament on `tests/parity/bbl-layer-object-labels/two-object.3mf`
at plate selections 0 and 1 to `stock_presets_ordered.rs`. Each compares
Native and Ares exit status, streams, inventory, result report, and complete
emitted G-code with only the generator line normalized. Run the focused
module in both official and seeded lanes, then run the existing loaded-preset,
refresh, sparse-slot, and variant controls unchanged.
