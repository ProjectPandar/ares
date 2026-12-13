# ARD: filament-group k-medoids dispatch port

## Boundary and non-negotiable decisions

Port the second grouping solver of the pinned upstream
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) into the existing Ares filament-group
context/enumeration modules. This is an upstream rewrite slice, not a new Ares pipeline
feature. Existing Ares scaffolding (the enumeration solvers, the remembered-group heap,
the flush scoring) stays; the missing solver and the faithful dispatch estimate replace
the three refusal sites that currently stand in for them
(`context.rs` small-enumeration and used-count refusals, `enumeration/manual.rs`
enumeration-count refusal).

Upstream boundary:

- Dispatch: `FilamentGroup::calc_min_flush_group` (`src/libslic3r/FilamentGroup.cpp:955-976`)
  chooses enumeration below `ENUM_THRESHOLD = 10000` and k-medoids at or above it,
  using `estimate_dedup_enum_count` (`:215-243`, constants `:36-37`). Called from
  `calc_filament_group_for_flush` (`:1313-1330`), which the manual-multi wrapper
  (`:1556-1568`) and `ToolOrdering::get_recommended_filament_maps`
  (`src/libslic3r/GCode/ToolOrdering.cpp:1752-1880`) both reach.
- K-medoids solver: `calc_group_by_kmedoids` (`FilamentGroup.cpp:418-462`),
  `FlushDistanceEvaluator` (`:628-666`), `KMediods` methods (`:689-953`),
  class layout in `FilamentGroup.hpp:219-275`, `DEFAULT_CLUSTER_SIZE = 16` (`:21`).
- Flow solvers used by initialisation and assignment: `MaxFlowSolver` and
  `MinFlushFlowSolver` over `MinCostMaxFlow`
  (`src/libslic3r/GCode/ToolOrderUtils.hpp:19-62,154-176`;
  `ToolOrderUtils.cpp:134-335,680-746`).

Non-negotiable budget decision: port `ClusteringBudget` as a fixed
`max_restarts = 30` with no wall-clock cutoff (`FilamentGroup.hpp:149-160`).
Upstream defaults are `timeout_ms = 3000`, `max_restarts = 30`, and the header
states the result depends on machine speed when the clock cuts restarts short.
Ares output must not depend on machine speed (Tier-1 includes WASM), so the Rust
port always runs exactly 30 restarts. Native equals this port whenever its 30
restarts finish inside the upstream budget, which holds for the committed
witnesses in both lanes.

Non-negotiable RNG decision: reproduce `std::mt19937` and libstdc++ `std::shuffle`
exactly, citing the libstdc++ 15 headers (both reference oracles are libstdc++
builds): `bits/stl_algo.h:3685-3691` (`__gen_two_uniform_ints`),
`bits/stl_algo.h:3734-3770` (shuffle fast path and fallback),
`bits/uniform_int_dist.h:252-278` (Lemire downscale `_S_nd`), and
`bits/uniform_int_dist.h:318-331` (the `__urngrange == UINT32_MAX` selection that
downscales with a 64-bit product from a 32-bit range). The existing
`slicer_context/rng.rs::Mt19937` already implements the engine (seeding
`1812433253 * (x ^ (x >> 30)) + i`, twist, tempering); this slice adds the
`std::shuffle` traversal on top of it. No external crate is added.

`KMediods::calc_cost` (`FilamentGroup.cpp:698-727`, declared
`FilamentGroup.hpp:253`) has no call site in the pinned tree (only the
declaration and definition exist); the clustering loop scores candidates with
`full_evaluate` (`FilamentGroup.cpp:886-889`). Dead code is not ported.

The dedup divisor is ported faithfully because it decides enumeration versus
k-medoids: nozzle classes are counted by `fnv_hash_nozzle(volume, group_id > 0)`
with no loaded filament (`FilamentGroup.cpp:82-101,230-243`). Upstream computes
factorials in signed `int`; exact counts that overflow `int` are computed here
with saturating wide arithmetic instead of reproducing overflow (upstream
undefined behaviour is not ported; see `ard-filament-group-factorial-overflow.md`
for the overflow shapes). The early exit is preserved: once the raw product
passes 10,000,000 the estimate returns that product before any divisor.

Included: the k-medoids solver (distance evaluator, seeded centre
initialisation, min-flush assignment, swap improvement, remembered groups),
the two flow solvers it needs, `std::shuffle` for `mt19937`, the faithful
dispatch estimate replacing all three refusal sites (auto-multi, single-head,
manual-multi), and equality tests for the thirteen-filament witness plus a
manual-mode witness reaching the same dispatch.

Deferred: dynamic-map regrouping, filament-switcher selection, match mode,
TPU split refusals (unchanged); loaded-filament (AMS) candidate selection
beyond the existing first-candidate behaviour for the headless CLI context;
custom layer sequences inside k-medoids scoring (upstream does not pass the
custom-sequence callback there either, `FilamentGroup.cpp:886-889` versus
`:397`); print-time scoring (`group_with_time` stays off in the static context).

Rust destinations:

- `slicer_context/rng.rs`: add `std::shuffle` traversal for `Mt19937`.
- `project_slice/gcode_emit/tool_ordering/filament_group/flow/`: max-flow and
  min-cost-flow solvers, split to stay within the file size limit.
- `project_slice/gcode_emit/tool_ordering/filament_group/kmedoids.rs` (and
  submodules as needed): distance evaluator and clustering loop.
- `filament_group/context.rs`, `context/inventory.rs`, `enumeration.rs`,
  `enumeration/manual.rs`: dispatch estimate and solver selection.

The static headless context has no loaded filaments, so `fnv_hash_nozzle` is
used with `loaded_filament = -1`, matching the upstream static call
(`ToolOrdering.cpp:3064` passes no nozzle status; `FilamentGroup.cpp:232-234`).
Cluster group sizes come from the existing per-head capacity computation
(upstream `calc_max_group_size`, `FilamentGroupUtils.cpp:88-104`; manual mode
uses unbounded group sizes per `FilamentGroup.cpp:1566`).
