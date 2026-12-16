# Single-extruder multi-nozzle filament grouping

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) admits a
printer with one physical extruder and an `extruder_max_nozzle_count` value
above one into the static filament grouping dispatch. The configured nozzle
count selects the multi-nozzle path, while the physical extruder count stays
one for flush matrices, inventory and map publication. Ares currently rejects
this combination and leaves saved Manual nozzle maps unchanged.

## Source and Rust boundary

Source paths start at `src/libslic3r`; Rust paths start at
`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/`.

1. `GCode/ToolOrdering.cpp:1553–1572,1579` derives the multiple-extruder and
   multiple-nozzle flags separately. `1763–1767,1807–1841` dispatches whenever
   multiple nozzles are configured: Manual calls
   `calc_filament_group_for_manual_multi_nozzle`, Auto For Match calls
   `calc_filament_group_for_match_multi_nozzle`, and Auto For Flush reaches
   the static flush enumeration. The TPU split at `1831–1836` runs only when
   multiple nozzles are not configured. In `mod.rs`, `check_scope` admits one
   or two physical heads for configured multiple nozzles, keeps the two-head
   TPU guard, and runs the automatic solver for a single head when the
   configured maxima contain a value above one. In `context.rs`, accept one
   head only for configured multiple nozzles and preserve the existing
   two-head validation.
2. `GCode/ToolOrdering.cpp:1477–1527` prepares one flush matrix per existing
   physical extruder from the first head-count blocks of
   `flush_volumes_matrix` and builds nozzle groups only for existing
   extruders. `GCode/ToolOrdering.cpp:1660–1669` and
   `FilamentGroup.cpp:955–976,1314–1329` keep physical-head limits separate
   from nozzle groups. In `context.rs`, derive the head count from
   `nozzle_diameter`, require a one-head matrix to contain at least the
   leading `total * total` entries and a two-head matrix to have
   `2 * total * total` entries, build one matrix per head, limit physical
   printability masks to existing heads, and pad geometric unprintable sets
   to the two-slot internal representation. In `context/inventory.rs`, store
   per-head entries in a vector whose length is the existing head count so
   empty-head detection and expansion ignore absent heads. In
   `enumeration.rs` and `kmedoids.rs`, store the matrices as a per-head
   vector; nozzle-centric scoring still indexes by each group's owning
   extruder.
3. `FilamentGroup.cpp:245–414,472–495,1314–1329` enumerates assignments over
   the expanded nozzle groups. `GCode/ToolOrdering.cpp:1682–1745,1846–1855`
   applies master preference only in flush mode and returns unchanged when a
   head has no nozzle. `ToolOrderUtils.cpp:1324–1494` and
   `MultiNozzleUtils.cpp:467–661` order nozzle fragments by physical extruder
   and compute change time from loaded head state. Existing `solve_manual`,
   `solve_multi_nozzle`, `sequence`, and `apply` publication already operate
   on nozzle groups and global group IDs; they need only the head-sized
   matrices and inventory. In `wipe_tower/type1/wall_gaps.rs`, derive the wipe
   depth from the original nozzle-change depth before an invalid last layer
   zeroes that change depth (`WipeTower.cpp:3423–3425`), so final-layer wall
   skip points match Native. For Manual, a saved volume vector not sized to the
   filament count stays on the Hybrid wildcard path at
   `GCode/ToolOrdering.cpp:1625–1636`. `apply` publishes the grouped extruder,
   volume and nozzle maps into the checkpoint and refreshed views, covering
   the short saved Manual vectors that the one-nozzle static path must not
   overwrite (`Print.cpp:4656–4745`).
4. `GCode/ToolOrdering.cpp:1828–1829` and `FilamentGroup.cpp:1107–1127` send
   Auto For Match with configured multiple nozzles through the match path,
   which throws `Empty ams filament in For-Match mode.` when the CLI producer
   supplies no machine filament records. In `context.rs`, route Auto For Match
   with configured multiple nozzles and either a BBL printer or one physical
   extruder to that slicing failure before the supported-mode check. Non-BBL
   machines with more than one physical extruder stay outside this change.

## Scope and deferred paths

The change covers one `nozzle_diameter` entry with any configured nozzle
maximum above one for Auto For Flush, Auto For Match and Manual on stock
Standard nozzle inventory without dynamic mapping, mixed slots or a filament
switcher. It covers one and multiple filaments, counts such as 2, 3 and `2,2`,
and BBL and non-BBL single-extruder printers. For Auto For Match it covers the
empty-AMS slicing failure produced by the headless CLI.

Deferred unchanged paths are non-BBL machines with more than one physical
extruder and their early trivial map (`GCode/ToolOrdering.cpp:1770–1805`),
two-head grouping, by-object sequential multi-nozzle automatic modes outside
the existing guard, Nozzle Manual, populated Hybrid or zero-count inventory
outside the existing admission rules, and loaded AMS tray records.

## Verification contract

Native `--export-3mf saved.3mf` resaves each tracked project in the active
reference lane, and both Native and Ares slice that saved project. Compare
exit status, stderr, normalized result report, output inventory, the config
map lines, and full G-code with the generator-line comparator. For Auto For
Match require exit 156, `Empty ams filament in For-Match mode.`, report
`return_code = -100`, and only `result.json` in the output directory.

The parity module `crates/ares-cli/tests/orca_parity/cli_single_extruder_nozzle_grouping.rs`
is wired from `case_support.rs`; the root `orca_parity.rs` file stays unchanged.
It pins these measured Native results in both lanes:

| Project | Overrides | Result |
| --- | --- | --- |
| `adaptive-cubic-bodies/x1c-stock.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1`; map_2 `0`; nozzle `0`; volume `0` |
| `bbl-jerk-tail-precision/stock-control.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1,1`; map_2 `0,0`; nozzle `0,0`; volume `0,0` |
| `bbl-jerk-tail-precision/stock-control.3mf` | max nozzle count 3 | exit 0; mode Auto For Flush; map `1,1`; map_2 `0,0`; nozzle `0,0`; volume `0,0` |
| `bbl-jerk-tail-precision/stock-control.3mf` | max nozzle count `2,2` | exit 0; mode Auto For Flush; map `1,1`; map_2 `0,0`; nozzle `0,0`; volume `0,0` |
| `bbl-jerk-tail-precision/stock-control.3mf` | max nozzle count 2, Manual | exit 0; mode Manual; map `1,1`; map_2 `0,0`; nozzle `0,0`; volume `0,0` |
| `adaptive-cubic-bodies/mk4-stock.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1`; map_2 `0`; nozzle `0`; volume `0` |
| `adaptive-cubic-bodies/mk4-stock.3mf` | max nozzle count 3 | exit 0; mode Auto For Flush; map `1`; map_2 `0`; nozzle `0`; volume `0` |
| `mk4-layer-change/mk4base-no-tower.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1,1`; map_2 `0,0`; nozzle `0,1`; volume `0,0` |
| `unclear-travel-lift-cancellation/unclear-after-lift.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1,1`; map_2 `0,0`; nozzle `0,1`; volume `0,0` |
| `bed-type-selection/empty.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1,1`; map_2 `0,0`; nozzle `0,0`; volume `0,0` |
| `unknown-key-config-block/p1s-bylayer-control.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1`; map_2 `0`; nozzle `0`; volume `0` |
| `mm-flush-into-infill-labels/base.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1,1`; map_2 `0,0`; nozzle `1,0`; volume `0,0` |
| `traditional-timelapse-tower-layer/a1-mini-two-slots.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1,1`; map_2 `0,0`; nozzle `1,0`; volume `0,0` |
| `adaptive-cubic-bodies/x1c-stock.3mf` | max nozzle count 2, Auto For Match | exit 156; empty AMS message |
| `bbl-jerk-tail-precision/stock-control.3mf` | max nozzle count 2, Auto For Match | exit 156; empty AMS message |
| `adaptive-cubic-bodies/mk4-stock.3mf` | max nozzle count 2, Auto For Match | exit 156; empty AMS message |
