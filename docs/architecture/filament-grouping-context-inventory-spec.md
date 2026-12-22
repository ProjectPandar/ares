# Automatic filament grouping refusal-context inventory and port plan

## Decision

This specification inventories every current refusal
`InvalidInput("unsupported automatic filament grouping context")` in the
filament-grouping adapter for TODO 280, records which shipped machine
profiles can reach each context, qualifies the Native behavior as
deterministic, and orders the port into independently testable slices. No
grouping code changes are part of this inventory.

The six refusal sites are F1-F6 below. F7, the layered-exclusion mixed-slot
check in `print/validate/layered_exclusion.rs:137`, is a separate validation
gap and is not part of this grouping work.

Two conclusions govern the port:

- `group_algo_with_time` is not ported. Checked-in fixture evidence and a fresh
  Native probe show the option is observationally inert in the 2.5.0 CLI
  grouping context because the print-time table it reads is never populated.
- Every refused context below has a deterministic Native result in both
  reference lanes. The remaining refusals are missing ported boundaries, not
  responses to nondeterministic or undefined upstream behavior. The contexts
  are therefore eligible to be ported in the reach order below.

## Authority and refusal sites

Source pin: OrcaSlicer v2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. Upstream paths are relative to
`src/libslic3r/`; Rust paths are relative to
`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/`.

| ID | Site | Refusal condition | Upstream dispatch |
| --- | --- | --- | --- |
| F1 | `filament_group/mod.rs:46` | `multiple_nozzles && !manual`, and either the physical head count is not 1 or 2, or TPU is classified outside the flush solver | `GCode/ToolOrdering.cpp:1824-1841`, `Print.cpp:4949-4981` |
| F2 | `filament_group/mod.rs:57` | automatic grouping with more than one object in by-object mode and a mode other than Auto For Flush, or more than two physical heads | `ToolOrdering.cpp:1799-1873`, `Print.cpp:3670-3743` |
| F3 | `filament_group/context.rs:106` | dynamic filament map enabled, filament switcher enabled, mixed slots outside resolved by-layer Auto For Flush, `extruder_max_nozzle_count` mismatch, or a head count other than two (or one multi-nozzle) | `ToolOrdering.cpp:1807-1873`, `Print.cpp:5040-5072` |
| F4 | `filament_group/context.rs:129` | mode outside `manual_multi_nozzle`, Auto For Flush, or no-rack Auto For Match | `ToolOrdering.cpp:1828-1855` |
| F5 | `filament_group/context.rs:175` | expanded physical-nozzle inventory is empty | `ToolOrdering.cpp:1640-1644`, `FilamentGroup.cpp:955-976` |
| F6 | `filament_group/context.rs:231-241` | auto multi-nozzle with a Hybrid or empty head and a used filament with no usable nozzle | `FilamentGroup.cpp:1379-1408`, `ToolOrdering.cpp:102-115,3095` |

F7: `print/validate/layered_exclusion.rs:137` refuses a layered print with
collision volumes and a mixed filament; upstream expansion is
`Print.cpp:170-216`. It is a separate validation gap and stays outside TODO
280.

Adjacent but distinct behavior:

- `filament_group/context.rs:108-121` already emits the typed slicing failure
  `Empty ams filament in For-Match mode.` for multi-nozzle Auto For Match
  with no machine filament records (`FilamentGroup.cpp:1112-1127`). It is the
  required result for several refused contexts once their earlier gates stop
  preempting it.
- `filament_group/mod.rs:152-171` already emits the manual-mode grouping
  failure (`ToolOrdering.cpp:1864-1873`).
- `recommend.rs:219-229` already emits the printable-after-group failure
  (`ToolOrdering.cpp:102-115,3095`); F6 currently preempts it with the
  generic unsupported refusal.

## Shipped-profile reach

A resolved shipped-profile inventory was generated from the pinned upstream
`resources/profiles` tree, resolving inheritance inside each vendor and then
by unique global name. It covered 14,813 JSON files: 1,194 instantiable
machine profiles, 3,259 instantiable process profiles, and 7,637 instantiable
filament profiles. Six utility JSON files without a profile name were
ignored.

Relevant distributions:

- Physical head counts: `1:975`, `2:183`, `4:25`, `5:10`, `8:1`.
- Configured multiple nozzles (`extruder_max_nozzle_count` value greater than
  one): four profiles only, all BBL H2C `[1,6]` (0.2, 0.4, 0.6, 0.8 nozzles).
- BBL dual-head machine profiles: 16 total: four H2C `[1,6]` and 12
  one-nozzle-per-head `[1,1]` (H2D, H2D Pro, X2D, four nozzle sizes each).
  These 16 are the only shipped machine profiles that enter the automatic
  grouping context at all; the other 203 multi-head profiles are non-BBL and
  take the trivial per-extruder return at `ToolOrdering.cpp:1799-1805` before
  the context is built.
- Shipped process profiles: 3,259 instantiable; 3,233 set `by layer`, 26 have
  no explicit value, and none set by-object or select a non-default
  `filament_map_mode`.
- Shipped filament profiles: 423 have exact type `TPU`; none set
  `filament_is_mixed`.
- Shipped machine profiles with dynamic map enabled: none. With a filament
  switcher: none. With hybrid `nozzle_volume_type`: none. With
  `extruder_nozzle_stats` present: none.
- Four X2D machine profiles set `group_algo_with_time=1`; all other shipped
  machine profiles leave it off.

Consequently, no remaining refusals F1-F6 are reached by a shipped profile
combination with every setting at its shipped default. The already-ported
static Auto For Flush contexts cover all 16 default-reachable BBL dual-head
profiles. The table below records reach under an explicit user configuration
on top of shipped profiles, which is how each remaining branch is counted.

| Context | Shipped-default machine profiles | Config-reachable machine profiles | Additional shipped inputs | Native result |
| --- | ---: | ---: | --- | --- |
| F2 no-rack dual-head by-object Auto For Match (non-TPU) | 0 | 12 (H2D/H2D Pro/X2D) | by-object process setting | exit 0; maps `2,2`, nozzle `1,1`, volume `0,0` |
| F2 no-rack dual-head by-object TPU | 0 | 12 | by-object process + any of 423 TPU filament profiles | exit 0; maps `2,2`, nozzle `1,0`, volume `0,0` (Ares currently slices with stale `1,2`/`0,1`) |
| F1 two-head multi-nozzle Auto For Match + TPU | 0 | 4 (H2C) | Auto For Match + 423 TPU filament profiles | exit 156; `Empty ams filament in For-Match mode.` |
| F1/F2 more than two diameters | 0 | 0 shipped | none; only crafted BBL 4-head fixtures | deterministic exit 0 on crafted BBL; H2C matrix requires export scaling fix |
| F2 H2C by-object Auto For Match | 0 | 4 | by-object process + mode | exit 156; `Empty ams filament in For-Match mode.` |
| F2 H2C by-object Manual | 0 | 4 | by-object process + Manual mode | exit 0; maps unchanged `1,2`, nozzle `0,1` |
| F3 dynamic filament map | 0 | 16 (all BBL dual-head) | explicit `enable_filament_dynamic_map=1` | exit 0; deterministic; 4-filament body differs from static |
| F3 filament switcher | 0 | 16 | explicit `has_filament_switcher=1` | exit 0; deterministic; body equal to static on two/four-filament probes |
| F3 mixed slots, remaining modes | 0 | 16 | user-defined mixed slot | by-object Auto For Flush exit 0 `2,1,1`; Auto For Match exits 156 empty-AMS |
| F3 maxima mismatch (`max=0`) | 0 | 16 if user edits nozzle stats | none shipped | crafted exit 0, maps `1,1`, nozzle `0,0` |
| F4 multi-nozzle Auto For Match non-manual | 0 | 4 (H2C) | mode change | headless already empty-AMS at line 115 except TPU F1; line 129 remains for nonempty `filaments_by_head` |
| F5 empty expanded nozzle inventory | 0 | 16 if user sets zero nozzle stats | none shipped | exit 156; `No valid nozzle found. Please check nozzle count.` |
| F6 Hybrid/empty head with unusable filament | 0 | 4 (H2C) with Hybrid/zero inventory | Hybrid or zero head plus printable/volume restriction | exit 156; `Grouping error: PLA cannot be placed in the left nozzle` |

The 203 non-BBL multi-head profiles (including 36 with more than two heads)
are not counted as reach for F1/F2 because `check_scope` returns the trivial
map before the context or dispatch. Single-head BBL profiles never satisfy
the automatic multi-head condition.

## Context details

### F1: multi-nozzle head count and TPU outside flush solver

`filament_group/mod.rs:42-47` refuses `multiple_nozzles && !manual` when the
physical head count is not 1 or 2, or when
`tpu_outside_flush_solver = uses_tpu && !(multiple_nozzles && (AutoForFlush ||
single_extruder))` holds.

The head-count subbranch has zero shipped reach. Four-head crafted BBL cases
(`nozzle_diameter` four entries) slice deterministically in Native both with
maxima `[1,1,1,1]` (F2 line 57) and `[1,6,1,1]` (F1 line 46); the latter
produced the same executable body as the two-head baseline in the probe.
Before a four-head port could succeed, Ares also has to admit the short
flush-matrices/config export path: with four heads and a two-head matrix,
Ares currently fails in `options/config_export/transform.rs` with
`Flush volumes matrix do not match to the correct size!` (`context.rs:58-64`
has the same size check). This stays deferred at zero shipped reach.

The TPU subbranch is real on the four H2C profiles: with Auto For Match and a
used TPU slot, `tpu_outside_flush_solver` becomes true and F1 refuses the
generic unsupported error before the Match dispatch. Upstream does not take
the dedicated TPU split for multi-nozzle printers
(`ToolOrdering.cpp:1831-1841`); it enters
`calc_filament_group_for_match_multi_nozzle` (`1828-1829`), whose
`calc_filament_group_for_match` throws the empty-AMS failure at
`FilamentGroup.cpp:1126-1127` because the headless project producer supplies
no machine filament records. Native therefore returns exit 156 with
`Empty ams filament in For-Match mode.`, not a generic grouping failure.
Non-TPU H2C Auto For Match already reaches the existing line 115 empty-AMS
error, confirming the only missing precedence is the TPU guard.

### F2: sequential non-Flush modes and more than two diameters

`filament_group/mod.rs:53-58` refuses automatic grouping when
`(sequential && objects > 1 && mode != AutoForFlush)` or when the head count
is not 1 or 2. The second condition is the zero-reach more-than-two-head
subbranch described under F1.

For the by-object subbranch, upstream `Print.cpp:3670-3743` collects the
per-instance layer filament lists and calls `get_recommended_filament_maps`
for every static mode, including no-rack Auto For Match and Manual. The
results separate by printer shape:

- No-rack dual-head BBL (`has_multiple_extruder`, no multiple nozzles), Auto
  For Match, non-TPU: `ToolOrdering.cpp:1838-1841` enters
  `FilamentGroup::calc_filament_group`, which tries Match and catches
  `FilamentGroupException` (`FilamentGroup.cpp:1097-1104`) before falling
  back to static flush grouping. Native slices deterministically and writes
  `filament_map = 2,2`, `filament_nozzle_map = 1,1`,
  `filament_volume_map = 0,0` for the shared-PLA two-object fixture.
- No-rack dual-head BBL, Auto For Match or Auto For Flush, TPU: the
  single-nozzle-per-extruder TPU split at `ToolOrdering.cpp:1831-1836` runs
  before the Match attempt and maps used TPU to the master extruder and other
  filaments to the other head. Native writes `filament_map = 2,2`,
  `filament_nozzle_map = 1,0`, `filament_volume_map = 0,0`; the zero is the
  unused non-TPU slot's split result, not a stale default. Ares currently
  treats this as `automatic = false` and skips the whole static publication
  block for multi-object sequential prints, so it slices with the stale
  configured maps `1,2` / `0,1`.
- H2C Auto For Match (`multiple_nozzles`): `ToolOrdering.cpp:1828-1829` calls
  `calc_filament_group_for_match_multi_nozzle` directly, which reaches the
  empty-AMS throw at `FilamentGroup.cpp:1112-1127`. Native exits 156 with
  `Empty ams filament in For-Match mode.`. Ares F2 refuses generic
  unsupported earlier.
- H2C Manual: `ToolOrdering.cpp:1824-1827` runs the manual multi-nozzle
  solver; Native slices with the configured map `1,2` and nozzle map `0,1`.
  Ares F2 refuses generic unsupported earlier.

The no-rack non-TPU case is the first successful context to port: its
by-layer no-rack Match solver already exists, and only sequential layer
collection/publication admission is missing. The TPU split map publication is
an adjacent F2/TPU gap that the inventory records for a following slice; it
must not be silently left at the configured map.

### F3: dynamic map, switcher, mixed slots, maxima and head count

`filament_group/context.rs:100-107` combines five predicates into one
generic refusal:

1. `enable_filament_dynamic_map` true. Upstream dynamic reorder is gated by
   `Print.cpp:5040-5072` on the flag, Auto For Flush, more than one nozzle
   diameter, and no used mixed slot. `ToolOrdering.cpp:3026-3060` plans
   per-combo-range nozzle maps and filament orders and publishes a selector
   result. The two-filament probe body is identical to static, but the
   four-PLA probe body differs from the static four-PLA body; this is an
   active context, not hidden equivalence. Deterministic in both lanes over
   two repeats. Porting it requires the per-layer selector map and GCode
   hotend/nozzle placeholder plumbing, so it is the largest slice.
2. `has_filament_switcher` true. `ToolOrdering.cpp:1566-1572` removes the AMS
   capacity limit by setting every head's group size to at least the total
   filament count, and `FilamentGroup.cpp:482-483` makes
   `select_best_group_for_ams` return the first candidate. In the headless
   context machine filament info is empty, so the selection branch already
   returns the first candidate (`:491-495`), leaving capacity as the only
   grouping difference that can affect addressed shipped fixtures. Native
   two- and four-filament switcher probes are deterministic and produce the
   same executable body as their non-switcher controls. Downstream switcher
   consumers (Type1 PETG tower clamp and CLI flag clearing) are already
   ported; only the context admission/capacity handoff is missing here.
3. Mixed slots. `rejects_mixed_slots` accepts a mixed project only for
   by-layer Auto For Flush when layer usage contains only physical component
   IDs. Existing successful ports cover unused mixed slots and resolved
   active mixed slots for by-layer Auto For Flush. Remaining branches:
   - By-object Auto For Flush with a mixed slot expands mixed slots to
     physical components before grouping (`Print.cpp:3673-3692,3715`); Native
     slices deterministically and publishes `filament_map = 2,1,1`,
     nozzle map `1,0,1`, volume `0,0,0` on the spaced active-mixed fixture.
     Ares rejects it because `print_sequence != ByLayer`.
   - Auto For Match with a mixed slot reaches line 106 before line 115 in
     Ares and returns generic unsupported; Native reaches the Match dispatch
     and returns the empty-AMS error, both by-layer and by-object.
   - An unresolved mixed slot id in Auto For Flush by-layer remains refused;
     the existing by-layer resolution path is expected to remove virtual IDs
     before grouping, so this guards malformed/unresolved state.
4. `!multiple_nozzles && maxima.iter().any(|count| count != 1)`. Zero-maxima
   crafted fixtures slice deterministically in Native with maps `1,1`,
   nozzle `0,0`, volume `0,0`, because the zero group contributes no physical
   nozzles; Ares rejects generically. Shipped profiles have no zero maxima.
5. Head count other than 2 (or 1 with multiple nozzles). No shipped context
   reaches this because the earlier F1/F2 and non-BBL trivial-map checks
   cover it; it remains a defensive invariant unless crafted malformed
   headers are later admitted.

### F4: supported-mode guard

`context.rs:125-130` allows only manual multi-nozzle, Auto For Flush, and
no-rack Auto For Match. Multi-nozzle Auto For Match reaches line 115 first in
the current headless producer and already returns the required empty-AMS
failure, except when TPU triggers the earlier F1 refusal. The residual line
129 refusal applies only if a producer supplies a nonempty `filaments_by_head`
to `filament_group::Input`; `h2c-auto-for-match-empty-ams.md` explicitly
requires that nonempty case to stay refused until a live inventory producer
is qualified. No current caller supplies one (`recommend.rs:160` passes an
empty slice), so this branch has zero current reach.

### F5: empty expanded nozzle inventory

When `Inventory::resolve(...).expand(...)` yields no physical nozzle groups,
Ares returns the generic unsupported error at `context.rs:173-176`. Upstream
`ToolOrdering.cpp:1640-1644` throws
`No valid nozzle found. Please check nozzle count.` immediately after
`build_nozzle_list`, before classification or candidate selection.

A crafted `extruder_nozzle_stats = ["Standard#0", "Standard#0"]` on either
H2C multiple-nozzle (`maxima [1,6]`) or no-rack dual-head (`maxima [1,1]`)
produces Native exit 156 with that exact stderr in both lanes and two
repeats. No shipped profile sets `extruder_nozzle_stats`, so default reach is
zero; all 16 BBL dual-head machine profiles reach it if a user sets a zero
inventory. The port is a typed slicing failure at the existing context
boundary, not a new solver branch.

### F6: Hybrid or empty head with no usable nozzle

`context.rs:229-242` guards the bounded solver on automatic multi-nozzle
contexts when a head is nominal Hybrid or effectively empty and some used
filament has no nozzle that is both physically allowed and volume-allowed.
Upstream does not have a matching early refusal: its solver can propose a
nozzle and the BBL post-group check
`check_filament_printable_after_group` (`ToolOrdering.cpp:102-115,3095`)
rejects an assignment whose head is not printable, while a volume
restriction that rules out every surviving nozzle can surface differently.

The valid recorded witness is H2C with nominal Hybrid/zero right inventory:
left `Standard#1`, right `Standard#0` (empty right head, fixture nominal
right head Hybrid), single PLA used, and `filament_printable = "2"` forbidding
left head. Native exits 156 with
`Grouping error: PLA cannot be placed in the left nozzle` (no trailing
period); Ares F6 returns generic unsupported. Both lanes and repeats agree.

A separate probe also recorded a configuration-normalization trap: changing
`filament_extruder_variant` to a single Standard entry while leaving the
original three-entry `filament_self_index` caused Native project load to
normalize the effective variant to High Flow, and the resulting Hybrid probe
sliced with `filament_volume_map = 1` instead of refusing. Future F6 RED
fixtures must keep `filament_self_index` and the effective variant list
consistent or use the printable-mask witness above. F6 has zero shipped
default reach because no shipped machine profile sets Hybrid volume or nozzle
statistics; the four H2C profiles reach it if the user configures that
inventory.

## Determinism and upstream UB audit

### Container and branch review

- `FilamentGroup.cpp` uses `std::map`/`std::set` for ordered candidate,
  filament, and nozzle collections. `select_best_group_for_ams` keeps the
  first candidate on ties and returns early for an empty machine inventory
  (`:482-495`), so its internal unordered map at `:538` is lookup-only.
- `try_merge_filaments` uses an unordered map keyed by identical filament
  properties; keys are disjoint and downstream access is lookup-only.
- `plan_filament_mapping_and_order` uses `std::unordered_map` for the
  reverse nozzle-loaded-filament lookup (`:1461-1512`) but iterates ordered
  vectors for every emitted layer match and queue.
- `ToolOrderUtils` flow containers (including `uv_unlink_limits`) are indexed
  by lookup and iterated over the ordered node vectors.
- `calc_filament_group_for_tpu` is commented out of the main dispatch
  (`FilamentGroup.cpp:1090-1097`) and reads the same absent print-time table
  (`:1338-1344`); it is not a reachable active branch in this context.
- K-medoids dispatch uses ordered enumeration-derived indices; the existing
  Ares port uses a fixed 30 restarts rather than wall-clock cutoffs, and its
  committed witnesses match Native in both lanes.
- No probe below showed repeat or lane divergence. The refusal contexts are
  eligible for porting under the UB rule; nothing in F1-F6 needs to stay
  refused for nondeterminism.

### `group_algo_with_time` (inert in the CLI path, do not port)

Twenty-two checked-in parity fixture archives embed
`"group_algo_with_time": "1"` in `Metadata/project_settings.config`, plus
five authoring JSON files. `ToolOrdering.cpp:1604` reads the key into
`context.speed_info.group_with_time`, but the same builder records at
`ToolOrdering.cpp:1531-1532` that there is no `print->get_filament_print_time()`,
leaving `speed_info.filament_print_time` empty. `FilamentGroup.cpp:206-212`
only evaluates `TimeEvaluator` when the flag is true, and `:675-685` sums the
empty table to zero; the TPU branch's table accesses at `:1338-1344`
default-insert zero. Dynamic planning forces `group_with_time = false` at
`ToolOrdering.cpp:3035,3180`. A direct Native probe with
`--group-algo-with-time=1` on the two-PLA H2C fixture produced the same
executable body as the default in both lanes. Reading the key is therefore
unnecessary until a print-time producer is wired; the existing ARD's
prohibition on inventing a print-time table remains in force.

### Native probe matrix

Each case was run twice with Native pinned to CPU 12 under
`RUST_MIN_STACK=67108864`, `ORCA_REPLAY_SEED=0`, once in the official lane
and once in the seeded lane, with fresh per-run output/temp directories.
Every repeat and both lanes were identical in exit code, stderr, map lines,
and executable body (after dropping the configuration block) unless noted.

| Case | Native result | Determinism note |
| --- | --- | --- |
| two-PLA H2C Auto For Flush baseline | exit 0; `filament_map 2,1`; nozzle `1,0` | reference |
| same + `enable_filament_dynamic_map=1` | exit 0; same maps/body | dynamic two-filament body equals static |
| four-PLA H2C static | exit 0; `2,2,2,1`; nozzle `3,2,1,0` | reference |
| four-PLA H2C dynamic | exit 0; same maps, different executable body | dynamic is active |
| two-/four-PLA H2C + `has_filament_switcher=1` | exit 0; same maps/body as static | body differs only in config comment |
| two-PLA H2C + `group_algo_with_time=1` | exit 0; same map/body as static | confirmed inert |
| no-rack dual-head by-object Auto For Match PLA | exit 0; `2,2`; nozzle `1,1`; volume `0,0` | success path |
| same with TPU | exit 0; `2,2`; nozzle `1,0`; volume `0,0` | Ares currently stale map |
| H2C by-object Auto For Match | exit 156; `Empty ams filament in For-Match mode.` | error path |
| H2C by-object Manual | exit 0; map `1,2`; nozzle `0,1` | success path |
| H2C Auto For Match with TPU | exit 156; empty-AMS message | F1 currently preempts |
| no-rack Auto For Match with TPU (by-layer) | exit 0; TPU split maps | control |
| H2C Manual with TPU | exit 0; configured map | control |
| spaced mixed H2C by-object Auto For Flush | exit 0; `2,1,1`; nozzle `1,0,1` | success path |
| spaced mixed H2C Auto For Match (by-layer/by-object) | exit 156; empty-AMS message | mixed gate currently preempts |
| crafted H2C `nozzle_diameter` x4, maxima `[1,6,1,1]` | exit 0; `2,1` | same executable body as two-head |
| crafted H2C `nozzle_diameter` x4, maxima `[1,1,1,1]` | exit 0; `2,1` | four-head M632 output differs |
| crafted H2C/no-rack maxima `[1,0]` | exit 0; map `1,1`; nozzle `0,0` | zero-maxima deterministic |
| H2C/no-rack zero nozzle stats | exit 156; `No valid nozzle found. Please check nozzle count.` | F5 exact error |
| H2C Hybrid/empty right head, printable right only | exit 156; `Grouping error: PLA cannot be placed in the left nozzle` | F6 exact error |

## Ordered port slices

Reach order uses shipped machine profiles that can enter the context plus
whether the triggering setting is an ordinary process/filament choice versus
a device-only flag, user-created mixed slot, or edited/zero nozzle inventory.
Within equal reach, smaller independent slices come before the per-layer
dynamic selector.

1. **F2 no-rack dual-head by-object Auto For Match, non-TPU (12 machine
   profiles).** First slice. The static no-rack Match fallback solver already
   exists; admit multi-object sequential publication using the existing
   sequential layer collection and map write-back. RED witness:
   `filament-group-sequential/by-object.3mf` with
   `extruder_max_nozzle_count=["1","1"]`, project and plate mode Auto For
   Match; Native pins `filament_map=2,2`, `filament_nozzle_map=1,1`,
   `filament_volume_map=0,0` and complete G-code in both lanes.
2. **F2 no-rack dual-head by-object TPU split publication (12 machine
   profiles x 423 shipped TPU filament profiles).** Publish the single-nozzle
   TPU split and its exact full nozzle map for multi-object sequential
   prints, matching Native `filament_map=2,2`, `filament_nozzle_map=1,0`
   (both Auto For Match and Auto For Flush). RED witness: the same spaced
   fixture with a TPU filament type in both lanes.
3. **F1 TPU + H2C Auto For Match empty-AMS precedence (4 H2C profiles x 423
   TPU filament profiles).** Stop classifying multi-nozzle Auto For Match TPU
   as outside the flush solver before the Match dispatch, so the existing
   typed empty-AMS failure and exit 156 match Native. RED witness:
   `h2c_auto_flush_tpu_and_two_pla.3mf` with mode Auto For Match.
4. **F2 H2C by-object Manual (4 H2C profiles).** Admit the existing manual
   multi-nozzle solver on multi-object sequential prints and preserve the
   configured map/nozzle output; Native slices with map `1,2`, nozzle `0,1`.
   RED witness: `filament-group-sequential/by-object.3mf` with H2C maxima and
   Manual mode.
5. **F2 H2C by-object Auto For Match empty-AMS precedence (4 H2C profiles).**
   Let the Match empty-AMS failure precede the sequential non-Flush refusal so
   the typed slicing failure replaces generic unsupported. RED witness: same
   spaced fixture in Auto For Match.
6. **F3 filament switcher (16 dual-head profiles with explicit flag).** Admit
   the flag in context construction, apply the capacity removal and
   first-candidate selection handoff, and verify complete G-code in both
   lanes on the two-/four-filament H2C probes and the existing Type1 PETG
   switcher controls. RED witness: two-PLA H2C with explicit
   `--has-filament-switcher=1`.
7. **F3 mixed slots in by-object Auto For Flush (16 dual-head profiles with
   a user mixed slot).** Expand virtual mixed slots to physical components for
   sequential grouping exactly as `Print.cpp:3673-3692,3715`, then publish
   the physical maps while preserving unused logical slots. RED witness:
   spaced active-mixed H2C fixture (`filament_map=2,1,1`, nozzle `1,0,1`).
8. **F5 empty nozzle inventory typed failure (16 dual-head profiles with
   zero stats).** Replace the generic refusal at `context.rs:175` with the
   typed slicing failure carrying `No valid nozzle found. Please check nozzle
   count.`. RED witness: zero `extruder_nozzle_stats` on H2C and no-rack
   dual-head.
9. **F6 Hybrid/empty unusable nozzle failure (4 H2C profiles with Hybrid or
   zero inventory).** Remove the conservative pre-solver refusal where the
   existing solver plus `check_filament_printable_after_group` produces
   Native's `Grouping error: PLA cannot be placed in the left nozzle`, or
   emit the equivalent typed failure at this boundary if the volume case
   requires it. RED witness: hybrid/empty right-head fixture with printable
   mask restricting to the right head.
10. **F3 dynamic filament map (16 dual-head profiles with explicit flag).**
    Deferred to the last 16-profile slice because it requires per-layer
    selector plans, map stitching, and G-code hotend/nozzle placeholder
    plumbing. RED witness: four-PLA H2C with
    `--enable-filament-dynamic-map=1` (body differs from static).
11. **Zero-reach guards.** F3 maxima mismatch (`[1,0]`), F1/F2 more than two
    diameters (including short flush-matrix export scaling), and F4 residual
    nonempty-`filaments_by_head` Match refusal have no shipped profile reach.
    Keep their typed refusals and document them until their prerequisites
    (multi-head matrix export, live inventory producer) are admitted; if
    ported, each needs its own Native-backed RED case first.

Every slice keeps the docs-first / failing-test / fix commit order, adds a
Native-backed RED case in both official and seeded lanes, and leaves all
later slices' refusals intact.
