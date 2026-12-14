# Self-index group walk on the saved unsliced export route

## Boundary

Upstream, inside the CLI filament refresh over the loaded project config
(`OrcaSlicer.cpp`):

- Stale-index regeneration (`:3516-3547`): the loaded
  `filament_self_index` is regenerated to `1..=filament_count` only when
  absent, out of range, below the filament count at its maximum, or
  shorter than the filament count. A stored index such as `1,2,1` at two
  filaments passes every term and survives.
- Old-group walk (`:3548-3560`): starting groups are derived by walking
  the stored index and opening a new group only when the value
  *increases* past the running filament; any other entry — including a
  trailing decrease — increments the current group's count. For
  `1,2,1` the counts are `[1, 2]`: the trailing entry belongs to the
  second filament's stored segment.
- Per-slot merge (`:3655-3811`): each slot splices its preset's variant
  values over its stored segment (`set_with_restore_2`), shifting later
  stored starts by the count delta (`:3796-3802`), so the variant tables
  end sized to the sum of the new per-slot variant counts.
- Rebuild (`:3836-3847`): `filament_self_index` resizes to the laid-out
  `filament_extruder_variant` size and refills from the new per-slot
  counts (`1,1,2,2` for two slots with two variants each).

Ares destination: `profiles/project_refresh/filament.rs` ports this
refresh. Its group derivation instead breaks the stored index into
consecutive equal runs and truncates to the filament count, so `1,2,1`
yields counts `[1, 1]`; the second slot then splices over one stored
entry instead of two, leaving a stray tail entry in every variant table
(five entries where Native writes four: the self-index rebuild pads the
extra entry with filament one, `1,1,2,2,1`). The slice replaces the
equal-run grouping with the upstream increase walk.

## Included

- Upstream old-group walk counts in `profiles/project_refresh/filament.rs`,
  on the saved unsliced export route's filament refresh.
- Witnesses: `tests/parity/bbl-type1-tower/support-short.3mf`,
  `tests/parity/bbl-type1-tower/whole-cubes-on.3mf`,
  `tests/parity/type1-generated-footprint/fillet-off.3mf` (stored index
  `1,2,1`, two filaments): self-index `1,1,2,2`, variant tables at four
  entries, whole `project_settings.config` equal to Native.

## Deferred

- The sibling width derivation in `profiles/catalog/cli_slots.rs`
  (fresh-STL merge) keeps its validity fallback; its ownership input is
  regenerated upstream of the walk, so the stale trailing-decrease shape
  is not reachable there on current inputs.
- The single-nozzle refusal on this route (separate slice).

## Verification

Native-resaved corpus inputs, plain `--export-3mf` on both binaries, both
parity lanes, comparing `Metadata/project_settings.config`:

- the three witnesses above: whole settings equal to Native;
- guards (zero pass-to-fail against the base): the existing
  filament-layout cohort on this route and the system-fill and spiral
  cohorts.
