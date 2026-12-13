# ToolOrdering wipe-tower continuity seeding (empty-layer extruders)

Upstream boundary: `src/libslic3r/GCode/ToolOrdering.cpp` — `fill_wipe_tower_partitions`
(`:1046-1236`), reached from both `sort_and_build_data` overloads (`:443`, `:479`).
Ares destination: `partitions::fill` in
`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/partitions.rs`,
called from `finish_layers` (`tool_ordering.rs`).

## Included behaviour

The vertical-continuity block (`ToolOrdering.cpp:1135-1211`), both sub-loops:

1. Sandwiched seeding (`:1154-1186`): entries strictly between the first and last
   `has_wipe_tower` indices are marked `has_wipe_tower`; an entry whose `extruders`
   is empty is seeded from the nearest previous non-empty entry's last extruder,
   else the nearest following non-empty entry's first extruder.
2. Gap insertion (`:1190-1210`): adjacent marked entries farther apart than
   `max_layer_height + EPSILON` are split by inserting virtual `LayerTools`
   (midpoint print_z, seeded extruder from the following entry else the preceding
   entry, following entry's partitions), re-evaluating the same index after each
   insertion.

Existing ported parts stay as-is: partition counting and downward propagation,
wrapping-detection marking, the marking pass (including the
`!belt_printer && print_z < object_bottom_z + EPSILON` clause, `:1092-1093`),
and the raft separation-gap insertion (`:1098-1128`, ported as `raft_gap`).

## Why

`process_layer` returns early when `layer_tools.extruders` is empty
(`GCode.cpp:6639-6641`). Empty object layers below a floating mesh (grid anchored
at the plate, `Slicing.cpp:820`) have no perimeters/fills, so `has_object` stays
false (`ToolOrdering.cpp:870`, `:894`) and the dontcare fallback (`:1040-1041`)
does not fire. On non-belt prints the marking pass flags every sub-`object_bottom_z`
entry `has_wipe_tower`, and the continuity block then seeds those sandwiched empty
entries, so `process_layer` emits their layer-change sections (template, retract,
wipe, fan marker; no extrusions). Without the block, a floating object with
normal support at `independent_support_layer_height=1` loses every empty
object-grid section below the mesh (204 vs 106 sections on the witness).

## Deferred / adjacent

- Belt empty-pair dropping stays where Ares already implements it (`collect` drop
  upstream at `GCode.cpp:2477-2484` has no direct schedule counterpart; the
  emission skip for belt chunks must be verified against the belt cohort after
  seeding, since seeding makes belt empty entries non-empty too).
- By-object scope passes `object_bottom_z` from the front layer
  (`ToolOrdering.cpp:491`) upstream; Ares currently passes the first extruding
  layer's bottom for both scopes. Verify with a by-object floating control;
  port the scoped value only if it diverges.

## Verification

Public-API parity witnesses, both lanes (official/seeded), full-output compare:

- Floating cube (mesh 15..25 mm) with normal support,
  `independent_support_layer_height=1`: byte-equal, 204-class section count
  (empty object-grid sections present below the mesh).
- Same geometry with `independent_support_layer_height=0`: control, byte-equal.
- Raft control on the plate: byte-equal.
- Cohorts: normal/tree/organic support, raft, wipe tower/prime tower, belt —
  no PASS-to-FAIL movement; fmt, clippy (native, wasm32, MSVC `ares-cli`).
