# Filament-colour grow / flush-matrix rebuild coupling

Slice: `header-expression-group-grow-b91` (on top of the rebased
chain). Destination boundary: the CLI colour-palette growth block
(`OrcaSlicer.cpp:3855-3862`) and its flush-matrix rebuild gate
(`OrcaSlicer.cpp:3866`), as ported by `prepare_palette` /
`rebuild_matrix` (`crates/ares-core/src/options/flush_matrix/preparation.rs`)
and the load-time palette growth (`f8248bdcc4`:
`project/load/settings.rs`, `project/raw_settings/filament_variants.rs`).
This is a source-cited port of one upstream block, not a new Ares-owned
mechanism. The absent-colour spec
(`docs/architecture/absent-filament-colour-spec.md`) keeps ownership of the
palette materialization itself; this note owns only the coupling between
that growth and the matrix rebuild.

## Upstream behavior included

- `OrcaSlicer.cpp:3855-3862`: when the authored `filament_colour` palette
  is absent or shorter than the filament count (`filament_settings_id`
  length, `:1823`/`:1893`), the option is materialized from its
  one-entry default and resized with `"#FFFFFF"` fill. The block records
  `filament_colors_grown`.
- `OrcaSlicer.cpp:3866`: the flush matrix is rebuilt when
  `filament_colors_grown` **or** a colour override / extruder-count /
  volume-type change occurred — in that same single step, over the padded
  palette. A malformed supplied matrix alone is not a rebuild trigger.
- Because upstream grows and rebuilds in one step, a short stored palette
  (`["#123456"]`, two slots) dumps palette `#123456;#FFFFFF` **and**
  matrix `0,156,33,0` (computed from the padded palette). An authored
  full-length palette never triggers a rebuild; the stored matrix is kept.

## The Ares split introduced by `f8248bdcc4`

`f8248bdcc4` moved the growth to load time so the writers that read the
documents raw (sliced/unsliced export, slice-info colours) see the padded
palette. That split the one single step in two: the palette is padded at
load (`project/load/settings.rs` direct-load route), but
`prepare_palette` later recomputes `grown` from the *raw palette length*
(`preparation.rs`: `filament_colour.0.len() < filament_count`), which is
now false. The rebuild trigger is lost; the matrix is recomputed/kept
from the pre-pad single-colour palette (symmetric `0,84,84,0` for the
short-palette witness) while the header palette still dumps padded.
Measured first-bad by bisect over `e5855f2b05..18582c18b1`:
`f8248bdcc4` (parent `9d01f30be2` good).

## Threading design

The growth itself does not move: the direct-load route keeps materializing
the padded palette into the raw the writers read (that half of the load-time
grow is correct and its absent-colour witnesses must keep passing). The
profile normalization does not grow the palette: on the GUI composition the
selection already sized palette and matrix, and the CLI profile route grows
coupled with the matrix rebuild in `prepare_palette` instead. What
changes is that the growth stops being silent:

1. `ProjectSettingsRaw` carries the grown fact as load-local state
   alongside the map (never serialized; the map alone is the document).
   `grow_filament_colour_palette` sets it exactly when it materializes
   or pads — the same condition upstream sets `filament_colors_grown`
   (count > 0 and palette absent/short against the settings-id count).
   A full-length authored palette leaves it false; clones inherit it, so
   every later boundary (materialized clone, refresh merge, export raw)
   sees the same fact the load route recorded.
2. `prepare_palette` computes
   `grown = raw.palette_grown() || (palette absent or short)`. The
   second term keeps the direct-STL/defaults routes (which never pass a
   load-grown raw) behaving as today. `rebuild_matrix` needs no change:
   `grown` already flows into its `changed` trigger.
3. The palette still grows exactly once (at load, into the raw);
   `prepare_palette` finds it full-length and does not grow again — it
   only forwards the recorded fact. No boundary grows silently any more:
   every growth is now observable by the one rebuild gate upstream
   defines.

Deferred / unchanged:

- The `Refresh` self-index rule and the palette-count rule from the
  absent-colour spec (`filament_settings_id` as the count source).
- `PreparationContext::palette_changed` (AMS sync colour edits) — a
  distinct, user-edit trigger; untouched.
- The GUI bundle path (deferred in the absent-colour spec, still
  deferred).

## Witnesses

Table-driven parity test (sibling of
`cli_compatible_expression_group.rs`, same Native-resaved ir3-v2 two-slot
base, one targeted in-test edit per case, generator-line-only byte
comparison, both `parity-official` and `parity-seeded` profiles):

- Short palette `["#123456"]`: Native and Ares dump
  `#123456;#FFFFFF` **and** matrix `0,156,33,0`. Failing-first at the
  test commit (matrix `0,84,84,0`), green after the threading fix.
- The other eleven stored-short shapes (self-index, expression groups,
  variant string, inherits/different columns, nozzle temperature,
  filament/volume maps) stay byte-equal — they guard the expression-group
  `set_at` grow below this fix.
- `f8248bdcc4`'s absent-colour export witnesses
  (`export_3mf_sliced/absent_colour.rs`) stay green: the palette still
  materializes at load for the writers.
