# X2D filament grouping with one nozzle per head

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) can assign every filament to head 1 even when only head 2 supplies a physical nozzle. The solver numbers available nozzles from zero. On machines configured for one nozzle per head, `ToolOrdering` reads those numbers back through a separate list with one entry per head.

## Source and Rust boundary

The source paths below start at `src/libslic3r`. The Rust paths start at `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/`. The existing static `Context` remains a temporary compatibility shell for `FilamentGroupContext`.

1. `PrintConfig.cpp:724–731,940–972` registers nozzle volume names and parses counts by volume. `GCode/ToolOrdering.cpp:1506–1526,1553–1557` uses the configured maximum when a head has no parsed entries. For a populated concrete head, `build_nozzle_groups` looks up the nominal volume. A missing key gives zero. In `context/inventory.rs`, replace the requirement that a single reported nozzle match that volume with the same lookup used for concrete multi-nozzle heads.
2. `MultiNozzleUtils.cpp:25–40` expands only positive counts and assigns dense group IDs. In `context.rs`, keep using this expanded list for the solver and reject an empty list before dispatch, as in `GCode/ToolOrdering.cpp:1640–1644`.
3. `GCode/ToolOrdering.cpp:1763–1767,1807–1808,1831–1841` selects the grouping path from the configured maxima and filament types. `FilamentGroup.cpp:955–972,334–340,391–415` enumerates assignments using the expanded list size. With one group there is just one assignment. In `enumeration.rs`, give each used filament group zero and leave unused entries at the master seed. The existing master preference skips a swap when a head has no nozzle (`GCode/ToolOrdering.cpp:1716–1722,1842–1856`).
4. `GCode/ToolOrdering.cpp:1859–1880,1901–1916` uses `build_default_nozzle_list` for the single-nozzle result. In `mod.rs`, use `nozzle_group::static_groups` for both the map lookup and the returned groups. Multi-nozzle results keep the expanded list. Previously admitted single-nozzle projects already expanded to one matching group per head, with the same IDs, nominal volumes and diameters as the default list.

## Scope and verification

This change covers static Auto For Flush with two heads configured for one nozzle each. A populated head must report a single key with count one and have a concrete nominal volume. Explicit zero, larger counts, multiple keys and populated nominal Hybrid heads remain outside this single-nozzle path. Manual grouping, the dedicated TPU filament split, multi-nozzle scoring and loaded AMS selection are unchanged.

Use Native `--export-3mf` saves of the three-PLA X2D default-purge project. The control has empty stats. In the other saves the first head reports `TPU High Flow#1`, `E3D High Flow#1` or `Extra High Flow#1`, and the second reports `Standard#1`. Both nominal volumes are Standard. These names describe nozzles. All three filaments are PLA.

In each reference lane, replay live Native and compare the ordered G-code with the public API and CLI using the generator-line comparator. Require identical API and CLI bytes. The variants must produce `filament_map = 1,1,1` and `filament_nozzle_map = 0,0,0`. The control must retain `1,2,1` and `0,1,0`. All four volume maps must be `0,0,0`.
