# No-rack automatic filament grouping

## OrcaSlicer v2.5.0 boundary

Source pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/libslic3r/GCode/ToolOrdering.cpp:1763–1767` computes
  `has_multiple_nozzle` from configured `extruder_max_nozzle_count` values
  greater than one and builds the one-entry-per-extruder default nozzle list.
- `ToolOrdering.cpp:1807–1808` builds the grouping context when there are
  multiple extruders or multiple nozzles. The multi-nozzle Auto For Match
  branch at `:1828–1829` calls `calc_filament_group_for_match_multi_nozzle`;
  the automatic branch for one nozzle per extruder at `:1838–1841` calls
  `FilamentGroup::calc_filament_group`.
- `FilamentGroup.cpp:1090–1127` tries Match grouping and catches
  `FilamentGroupException` when machine filament records are empty, then falls
  back to Flush grouping at `:1314–1329`. The empty-AMS exception at `:1117–1127`
  remains the result for the multi-nozzle Match path.
- `ToolOrdering.cpp:1846–1855` applies `apply_master_extruder_preference` and
  the second AMS selection only when the grouping context is Flush mode. A
  no-rack Auto For Match request that falls back to Flush grouping remains in
  Match mode and therefore does not apply the outer master preference.
- `ToolOrdering.cpp:1859–1880,1901–1916` keeps the default one-nozzle-per-head
  list for results from a one-nozzle-per-extruder context.

## Rust boundary

`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/context.rs`
rejects every automatic mode except Auto For Flush at lines 110–112, including
Auto For Match when `has_multiple_nozzle` is false. It already performs the
empty-AMS slicing failure for the multi-nozzle Auto For Match branch at lines
99–108; that failure stays in place. Admit no-rack Auto For Match while keeping
the multi-nozzle empty-AMS failure and other unsupported modes.

`filament_group/mod.rs` lines 81–84 applies the master-extruder preference to
every non-manual result. Restrict that post-solver preference to Auto For
Flush, matching `ToolOrdering.cpp:1846–1855`. Preserve the existing
`static_groups` publication path for one-nozzle-per-extruder results.

## Scope

- Admit static no-rack Auto For Match requests when configured maxima do not
  select multiple nozzles.
- Keep the multi-nozzle Auto For Match empty-AMS slicing error.
- Apply the outer master preference only for Auto For Flush; no-rack Auto For
  Match uses the flush fallback without that outer swap.
- Preserve Manual, Nozzle Manual, dynamic-map, filament-switcher, mixed-slot,
  TPU, and multi-nozzle behavior.

Detailed no-rack nozzle inventory and physical solver publication are separate
work.

## Verification

Use tracked `tests/parity/validation/print-bed-two-plates.3mf` with plate
selector `2` and `--filament-map-mode 'Auto For Match'`, plus Auto For Flush
and Manual controls on the same plate. Compare normalized result reports and
the emitted map lines; do not require whole-G-code equality across the existing
configuration-header omission. Retain the multi-nozzle empty-AMS rejection
control on `h2c-manual-hybrid/mixed-high-flow.3mf`.
