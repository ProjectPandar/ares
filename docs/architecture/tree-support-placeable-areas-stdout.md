# Tree-support placeable-area stdout warnings

## Upstream boundary

`TreeModelVolumes` starts with `m_precalculated = false`
(`Support/TreeModelVolumes.hpp:443`). `TreeModelVolumes::precalculate` sets it
true as its first action (`Support/TreeModelVolumes.cpp:209-212`), before any
dependency cache is built.

`TreeModelVolumes::getPlaceableAreas` (`Support/TreeModelVolumes.cpp:411-425`)
first snaps the requested radius with `ceilRadius`, then probes
`m_placeable_areas_cache` at `{radius, layer_idx}`. On a cache miss, when
`m_precalculated` is true, it writes a Boost log record and calls
`tree_supports_show_error(format("Not precalculated Placeable areas requested,
radius %1%, layer %2%", radius, layer_idx), false)` (`:416-418`). The warning
is emitted before either result path: `orig_radius == 0` returns
`getCollision(0, layer_idx, true)` (`:420-422`), while a nonzero radius runs
`calculatePlaceables` and retries the lookup (`:423-424`).

`tree_supports_show_error` (`Support/TreeSupportCommon.hpp:611-613`) is the
beta diagnostic printer:

```c
printf("Error: %s, critical: %d\n", message.data(), int(critical));
```

It writes directly to stdout, does not deduplicate, and does not consult any
logging level or CLI debug setting. A single miss therefore prints one line
with the snapped radius, layer index, and `critical: 0`; repeated misses print
one line each in miss order. Cache hits are silent.

The shipped-profile sweep found three stdout-only divergences: CoLiDo DIY 4.0
V2 0.4 nozzle and CoLiDo SR1 0.4 nozzle each print six copies of
`Error: Not precalculated Placeable areas requested, radius 0, layer 0,
critical: 0` on `overhang.stl`, and iQ TiQ2 0.4 Nozzle prints four copies. G-code,
result data, and inventories otherwise match.

## Ares destination

Ares `TreeModelVolumes` has the same placeable-area cache and
`placeable_areas` miss paths (`tree/model_volumes/placeable.rs:10-27`), including
the radius-zero collision fallback, but it tracks no `precalculated` state and
returns a miss silently. `organic::generation` calls `precalculate` before tree
construction (`tree/organic/generation.rs:112`).

Core must not write to stdout. Add precalculation state to `TreeModelVolumes`,
set it at the start of `precalculate`, and report a typed tree-support
diagnostic on every `placeable_areas` cache miss while precalculated. Report
with the snapped radius and layer before the radius-zero fallback or
`calculate_placeables`, preserving miss order and emitting one diagnostic per
miss with no deduplication or logging-level gate. The CLI formats and writes
the upstream stdout line (`Error: Not precalculated Placeable areas requested,
radius {radius}, layer {layer}, critical: 0\n`) through its output channel; the
CLI file logger is not the destination.

Attach the stdout diagnostic callback to every CLI slicing route that creates
a `SlicerContext` for project/STL slicing, including direct STL, the `slice`
subcommand, saved/direct 3MF, plate slicing, assembly, and 3MF export routes.
Core context cloning must preserve the callback; default API callers without a
callback remain silent.

## Included

- Track `TreeModelVolumes::precalculate` state from the start of the upstream
  `precalculate` boundary through a cache-miss diagnostic for placeable areas.
- Return the exact radius/layer diagnostic from core for every precalculated
  cache miss, including radius zero and repeated misses, before fallback or
  recalculation.
- Print the exact upstream stdout line from the CLI channel, in miss order,
  with no deduplication and independent of debug/file logging.
- Cover the three shipped witness presets with Native-backed tests that compare
  complete stdout and normalized G-code.
- Record the intentional fixed-seed deviation for template random placeholders
  in `docs/architecture/ard-template-rng-seeded.md`.

## Deferred

Other `tree_supports_show_error` call sites (`Not precalculated Collision`,
`Holefree Collision`, `Avoidance`, and `Wall restriction`) and their Boost log
records are outside this sweep item and remain unchanged. The warning does not
alter cache keys, radius snapping, radius-zero collision fallback, placeable
geometry calculation, support toolpaths, G-code, or `result.json`. The template
RNG seed remains fixed at the caller-supplied value; upstream wall-clock seeding
is not ported.
