# Belt outer brim with two ordinary slots

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) does not generate a flat-bed brim for belt printers: `src/libslic3r/Brim.cpp:928–945` returns before flat-bed geometry and extruder-group assignment (`:490–525`). On the belt path, `Print.cpp:3519–3537` finishes support and then calls `generate_belt_brim` for each print object; `BeltBrim.cpp:504–516` supplies the outer ring. Placement by itself does not change the brim's owner or filament.

`PrintObject.cpp:1395–1407` selects the minimum positive configured outer-wall filament across the owning object's regions. The witnessed input does not set a positive outer-wall ID, so `:1407` returns slot 1 for both placements. `GCode/ToolOrdering.cpp:999–1030` schedules apron and coincident bands with that slot and `:325–330` converts to zero-based IDs. `GCode.cpp:6263–6266,7609–7616` selects the matching tool pass by subtracting 1: slot 1 prints as T0, not the internal-solid tool. `GCodeWriter.cpp:793–800,815–824` writes the `T` prefix and selected logical filament ID for this flavor.

## Rust boundary

`crates/ares-core/src/project_slice/belt/brim/mod.rs:67–81` admits active multi-placement brim only with one configured slot. Widen only that admission predicate for the witnessed by-layer case: two ordinary configured and used slots, two active outer-only brim placements sharing one resolved brim tool (T0 in the witness), with neither enabled nor enforced support and no belt purge. The fixture's other tool, T1, prints internal solid infill. Establish the common tool from the owning configured regions, not from active layer overrides, using the same rule that `BeltBrimPlan` already uses (`belt/brim/mod.rs:224–233`). Do not infer it solely from the configured slot count or switch brim generation to the current tool.

The single-slot and brimless branches keep their existing conditions, including the single-slot outer-only behavior with enforced layers. The placement, materials, support and purge guards in `project_slice/belt.rs` stay in place. Existing generation, scheduling and emission remain unchanged; the admission scaffold only exposes their supported upstream behavior. Other two-slot brim styles, different brim tools across owners, and support/purge combinations stay outside this change.

## Observable behavior

Use synthetic across-belt placements at X45 with positive outer brim width and two ordinary role filaments; the existing Native reference demonstrates positive relative-E brim extrusion on both copies under T0 and internal solid extrusion under T1. Assert those observations in the executable stream, then compare complete ordered Native and Ares output with the existing generator/timestamp normalization. Do not encode the measured move count as an expectation.

Keep a single-slot Auto brim control with positive brim extrusion and whole-file parity. Keep a two-slot brimless control with the same role split, both tools and no brim moves; ordinary no-brim placements already have a public parity case. Run all three through the saved-project CLI in official and seeded modes, with installed profile resources and a fresh enum artifact directory per run.
