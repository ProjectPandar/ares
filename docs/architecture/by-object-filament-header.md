# Used-filament order in by-object G-code headers

Port the `; filament:` order from OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) on Ares `5d8a027c649f2cd57351d19ff25b4ca9489095b6`. The order depends on print sequence, not on whether the model uses mixed filaments or a tower.

## Upstream and Rust boundaries

`Print.cpp:3670–3696` collects the filament inventory from per-object layers before mixed-slot resolution, expands logical slots into physical components, and calls `FilamentGroup.cpp:617–625` (`collect_sorted_used_filaments`) to form a sorted union. `Print.hpp:1243–1247` stores the inventory and `GCode.cpp:4289–4296` writes its one-based IDs. The by-layer branch instead stores `ToolOrdering::all_extruders()` (`Print.cpp:3813`). When priming all tools, `GCode/ToolOrdering.cpp:1245–1281` moves the first printing tool to the end of that list.

`crates/ares-core/src/project_slice/gcode_emit/header.rs` currently reads `Schedule::tool_ordering.all_extruders()` for both sequences. Replace that shared header input for by-object printing with the ascending used-filament order; retain the existing by-layer input. For the witnessed projects, both physical components are already in the scheduled inventory. This slice changes ordering, not inventory membership. It does not claim parity when authored mixed components and scheduled tools differ, or change first-layer inventory, cross-object transitions, startup, tower planning, or extrusion. In particular, leave the priming order in `tool_ordering/statistics.rs` intact for its existing consumers.

## Public parity

Use a stock Ender-3 Type2 project with one object and two disjoint parts, assigned ordinary physical filaments 1 and 2. With the tower on, both sequences print on T0 and T1 and emit 15 tower blocks. Native exports `; filament: 1,2` by object and `; filament: 2,1` by layer. With the tower off, Native still exports `1,2` by object and emits no tower. A second by-object tower-on project uses a per-part linear gradient on slot 3 with components `1,2`; ordinary top and bottom surfaces register both tools. Native exports `1,2` and emits 59 tower blocks.

Require complete ordered G-code parity with official and seeded Native through the public API and CLI, normalizing only generator metadata. Before the fix, only the two by-object tower-on witnesses differ, at byte 180: Ares exports `2,1` while the remaining output matches. After the fix, all four must pass. Verify both lanes against the base with paired broader sequential, mixed-filament and tower cases, compare raw output across one and four cores, and verify unchanged raw Ares output for the passing controls.
