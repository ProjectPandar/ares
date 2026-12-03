# Grid support and outer brim on a single belt placement

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) finishes support generation before generating belt brim for each print object (`src/libslic3r/Print.cpp:3519–3537`). Neither that call nor the obstacle calculation in `BeltBrim.cpp:403–435` requires a second placement. The brim clears the installed support fills of its owner using their spacing coverage, as described in [Outer brim around belt copies with Grid support](belt-grid-support-outer-brim.md).

A saved project containing one placement of a single-part overhang, one filament, by-layer X45 printing, automatic normal Grid support, and a 4 mm outer-only brim slices in Native. At Y0.325 and Z100.567, a brim extrusion starting at X49.229 ends at X52.18 with support, compared with X53.0 without support. Both reference lanes show this change. On `f44f831c8`, Ares rejects the combined project as `belt_printer: support`; the support-only and brim-only variants both match complete ordered Native G-code in both lanes.

## Admission and scope

In `crates/ares-core/src/project_slice/belt/brim/mod.rs`, `admits_grid_support` requires exactly two placements. `belt.rs` uses its result to admit Grid support and brim together. Extend the predicate to accept exactly one placement as well, keeping the existing requirement for one resolved owner and one configured and used filament. Keep the by-layer X45, single-part, automatic normal Grid, positive-width `outer_only`, unpainted and unenforced support, zero-raft, and no-purge limits. Do not change admission for more than two placements, distinct owners, multiple filaments, other brim or support modes, or validation and advisory behavior.

Reuse the existing support layers, owner-local spacing obstacles, tool ordering, and extrusion emission. No geometry change is proposed. If admission reveals a whole-file mismatch, record the first difference before expanding the scope.

## Verification

Use three public CLI cases from the same saved single-placement project: Grid support with outer-only brim, Grid support without brim, and outer-only brim without support. Require the Native combined case to emit positive-extrusion support and brim and show the shortened brim segment relative to brim-only; do not assert move counts. Before the admission change, only the combined case must fail on Ares at `belt_printer: support`. Afterward, compare complete ordered G-code for all three cases in the official and seeded lanes, using pinned resources, fresh enum artifact directories, and only the existing generator/vendor timestamp normalization.

Require raw Ares output for both controls to remain byte-identical to the base. Retain the two-placement combined case in the belt suite and require the exact broad name diff to contain only the three new single-placement cases, with no pass-to-fail transitions in either lane.
