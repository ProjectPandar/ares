# Sequential clearance in saved sliced exports

For `--slice 1 --export-3mf` on a single saved BBL-family plate, OrcaSlicer
2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) makes the same
[sequential clearance decision](cli-selected-sequential-arrange.md) as
it does for a standalone slice.

## Placement and export

`OrcaSlicer.cpp:1370,1911–1916,4356–4358` stores the imported rod, lid
and radius clearances as floats and resolves the current values as doubles.
After processing `--arrange 0` at `:5051–5066`, Native can still arrange
an unchanged bed when the selected plate prints by object and a nonzero
saved clearance differs from its resolved value (`:5290–5311,5329–5343`).
A rod height of 47.4 rounds to 47.400001525878906 as a float. A height of
47.5 survives the conversion exactly.

`libslic3r/Arrange.cpp:160–185,1301–1337` packs the selected items and
`OrcaSlicer.cpp:5984–5987,6011–6013,6058–6064` applies their placements.
`libslic3r/PrintApply.cpp:206–218` takes each instance shift from its
transform. `libslic3r/GCode.cpp:4664–4666,9358–9376,11644–11648` uses
that origin for the travel to the first perimeter point. Keeping the
saved poses changes both travel and predicted time. The plate bounds
and print object IDs also come from the arranged print
(`OrcaSlicer.cpp:8015–8024`).

## Rust boundary

In `crates/ares-core/src`, enable the existing saved CLI clearance check
in `project_slice/validated.rs` for full single-plate saved catalog exports.
Keep `project_slice/state/placement.rs` responsible for the decision and
`plater/arrange_job/cli.rs::arrange_cli_project_plate` responsible for packing.
Carry the completed arrangement through the selected `Project` view and
`project_slice/gcode_emit/archive.rs` to `project/export/sliced.rs`.
Use that result for the existing transform copy and print ID adjustment
so the saved model agrees with the first-layer bounds and embedded G-code.

Leave multiple plates, all-plate selection, minimum saves, preset refresh,
replacement, sequence metadata resolution and time estimation unchanged.

## Verification

Have Native resave the `filament-group-sequential` by-object, incoming-tool,
shared-tool and by-layer projects. Slice the same saved bytes with both
CLIs. Repeat the by-object case with `--arrange 0`. Also resave the by-layer
project by object with rod heights 47.4 and 47.5. Only the by-layer and
exact-height controls retain the original positions. Compare successful
exits, stable reports and complete sliced archives in both reference modes
using the existing ZIP, object record, generator line and checksum rules.
