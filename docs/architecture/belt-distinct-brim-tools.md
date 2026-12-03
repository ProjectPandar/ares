# Belt outer brims with different owner tools

## Upstream behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/Print.cpp:3519–3537` generates brim for each print object. `PrintObject.cpp:1395–1407` selects the lowest positive configured outer-wall filament over that object's printing regions, falling back to slot 1. `GCode/ToolOrdering.cpp:999–1030` registers each owner's apron and coincident bands on its own 1-based filament. `GCode.cpp:6263–6266,7609–7616` matches each band to the zero-based tool pass for that owner. There is no requirement for two objects to choose the same tool.

## Rust change

Relax only the common-tool requirement in `crates/ares-core/src/project_slice/belt/brim/mod.rs:68–100` on base `fe626b8ff`: remove the equality comparison at `:97` and its first-owner lookup. Rename the predicate as appropriate at its call site, `project_slice/belt.rs:177–184`, without changing its bounds. Admission still requires two placements, two ordinary configured and used slots, active outer-only brim with positive width on both, and no enabled or enforced support or belt purge. The single-slot and no-brim routes keep their existing rules. No change to the per-owner filament selector at `belt/brim/mod.rs:102–110`.

**Generation, ordering and emission already carry each owner's filament; no changes are planned in those paths.** Paths below are relative to `crates/ares-core/src/project_slice/` on the same base:

| Stage | Existing Rust implementation |
| --- | --- |
| Generate | `belt/brim/mod.rs:43–51,252–257` builds one plan per owner and stores that owner's selected filament with its apron and coincident bands. `gcode_emit/layers/schedule.rs:135–154` passes those plans to tool ordering. |
| Schedule | `gcode_emit/tool_ordering.rs:324–332` collects each owner's plan. `gcode_emit/tool_ordering/initialize.rs:35–52` includes apron heights and inserts the plan's 1-based filament for every nonempty apron or coincident band. `gcode_emit/layers/schedule/belt_brim.rs:16–53` preserves object ownership on both kinds of entries. |
| Emit | `gcode_emit/layers/belt_brim.rs:28–49,72–155` retains the owner and tool in each entry, filters aprons and visited coincident bands by tool, and selects the recorded tool for any unvisited coincident band. `gcode_emit/layers/drive.inc:237–243,316–338,377–382` invokes those paths. |

Source inspection identifies the admission guard as the only known blocker. Whole-file equivalence after relaxing it is not yet measured. If the narrow change yields an ordering or motion mismatch, stop at the first difference and revise the scope before changing generation or ordering.

## Verification

Use a saved by-layer X45 project with two separated, single-part owners and ordinary logical slots, 4 mm outer brim, no support or purge. Assert positive relative-E brim extrusion in each owner's spatial footprint under its own wall tool, with no other tool extruding brim in that footprint. The measured Native witness prints the left brim on T0 and the right on T1. Do not assert exact move counts.

Keep the shared-tool outer-brim case (both brims and outer walls on T0, internal solid infill on T1) and the matching distinct-owner project with brim disabled (both wall tools present, no brim extrusion). In official and seeded lanes, compare the full ordered CLI G-code using the existing generator/vendor-time normalization. Before the fix, only the distinct-tool brim case should fail at `multi_placement_brim`. At the clean tip, verify the belt broad name diff with no baseline pass becoming a fail, and compare raw Ares G-code for both controls against the accepted behavior.
