# Tree support: the precalculated-collision message on stdout

## OrcaSlicer boundary

`src/libslic3r/Support/TreeSupportCommon.hpp:611-613` prints
`tree_supports_show_error(message, critical)` directly to stdout as
`Error: {message}, critical: {int(critical)}\n`, without deduplication or a
logging-level gate.

`TreeModelVolumes::precalculate` sets `m_precalculated = true` as its first
action (`src/libslic3r/Support/TreeModelVolumes.cpp:209-212`). The collision
lookup is `getCollision` (`:344-355`):

- snap the requested radius with `ceilRadius(orig_radius, min_xy_dist)`;
- look up `m_collision_cache` at `{radius, layer_idx}`; a cache hit returns
  silently;
- on a miss, when `m_precalculated` is true, log the Boost record and call
  `tree_supports_show_error("Not precalculated Collision requested.", false)`
  (`:350-353`) before calculating the missing entry and retrying.

The other `tree_supports_show_error` sites in `TreeModelVolumes.cpp` (`:376`,
`:400`, `:403`, `:418`, `:444`) and `TreeSupport3D.cpp` (`:671`, `:856`,
`:1016`, `:1766`, `:2022`, `:2540`, `:2573`, `:2602`, `:2666`, `:2772`) share
the same printer.

## Witness survey

Every project in the tree with organic tree supports enabled (tree support
type with a style resolving to `tree_organic`: 50 projects in `tests/parity`,
2 elsewhere in the repository, 1 in `.generated-fixtures`; 53 projects) was
run with the five requested argument sets each as a separate CLI invocation
(`--slice 0`, `--orient 1 --slice 0`, `--rotate 30 --slice 0`,
`--scale 1.1 --slice 0`, `--repetitions 2 --slice 0`), plus the combined route
forms `--rotate 30 --scale 1.1 --slice 1` and `--repetitions 2 --slice 1`
(371 valid runs; combining all transforms in one invocation is rejected with
rc 254 by both engines). Five non-organic tree-style projects were also
screened (35 runs) and produced no messages.

Only two of the sixteen call-site messages appeared:

- `TreeModelVolumes.cpp:418` — `Error: Not precalculated Placeable areas
  requested, radius 0, layer 0, critical: 0` — 47 occurrences: 9 each for
  `validation/skirt_wipe_tower_flush/skirt-flush-support.3mf` under
  `--slice 0`, `--scale 1.1 --slice 0`, `--rotate 30 --scale 1.1 --slice 1`,
  and `--repetitions 2 --slice 1`; 7 under `--rotate 30 --slice 0`; and 4 for
  the generated fixture `validation/tiq2-type2-enabled.3mf` under
  `--repetitions 2 --slice 1`. Each row repeats the same line consecutively;
  Ares already matches this stdout (existing
  `stock_presets/tree_support_placeable_stdout.rs` tests also cover it).
- `TreeModelVolumes.cpp:353` — `Error: Not precalculated Collision requested.,
  critical: 0` — once, the final line of stdout for
  `organic-first-layer-roof-tips/witness.3mf` under `--orient 1 --slice 0`.
  Ares currently omits it. This is the only stdout difference in the survey.

## Rust boundary

`TreeModelVolumes` already has the `precalculated` flag and the same
collision cache-miss path (`support_material/tree/model_volumes.rs`), but no
typed diagnostic for this miss. Add `TreeSupportDiagnostic::
NotPrecalculatedCollision`, emit it from `TreeModelVolumes::collision` on a
cache miss while `precalculated` is true, before calculating, and print the
exact upstream line in `ares-cli/src/diagnostics/preset.rs`. Reports from
frozen parallel loop items keep the serial item order through
`model_volumes/lookup.rs`.

## Other call sites

All other call-site control-flow branches already exist in Ares, but no witness
in the survey reaches them, so their messages are not changed here:
`TreeModelVolumes.cpp:376` (`holefree.rs` cache miss), `:400`/`:403`
(`avoidance.rs` cache miss, `to_model` split), `:444` (`wall.rs` cache miss,
`minimum_xy` split), `TreeSupport3D.cpp:671` (`tip_sampling.rs` fixpoint),
`:856` (`area_growth.rs` negative offset branch), `:1016`
(`rich_interface_placer.rs` `support_rests_on_model` guard), `:1766`
(`single_area/radius.rs` catch-up block, without the lost-area threshold
check), `:2022` (`layer_growth.rs`, already wired as `PotentiallyLostBranch`),
`:2540`/`:2573` (`pathing.rs` bypass/after-merge blocks, without the tiny-area
check), `:2602` (`nodes.rs` `set_points_on_areas` missing point),
`:2666` (`nodes/model_contact.rs` no gracious placement), and `:2772`
(`nodes.rs` uninitialized influence area).

## Included and deferred

Included: exact collision-miss stdout line, typed core diagnostic, CLI print,
and the `organic-first-layer-roof-tips/witness.3mf --orient 1 --slice 0`
witness test (whole stdout, count and order compared).
Deferred: messages of the remaining call sites until a witness reaches them.
No G-code, geometry cache, or parallel scheduling changes.
