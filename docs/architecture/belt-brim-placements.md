# Outer brim on multiple belt placements

Reference is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/`.

## Geometry and placement

`PrintApply.cpp:193–218,1945–1959` gives each printable belt copy its own
`PrintObject`. `Print.cpp:3519–3537` runs brim generation on each object
once support generation finishes. Store each `BeltBrimPlan` by its print
object index in `belt/brim/` and keep its band geometry in that object's
local slicing coordinates. Reuse the single-placement footprint, floor,
line lattice, and flow.

`BeltBrim.cpp:403–435,561–595` queries each object's slice near the band's
physical Z for both the coincident brim and the apron. Translate a slice
by that object's placement shift relative to the owner before testing
bounds and adding its polygons. In `belt/brim/bands.rs`, apply the same
slice selection and translated overlap check before clipping band paths.
The support coverage branch of the source remains deferred.

## Scheduling and emission

Register each apron band with tool ordering before the plate Z merge
(`GCode/ToolOrdering.cpp:563–580,1001–1033`). Retain a coincident object
layer with real brim paths. `GCode.cpp:2337–2388,2492–2540` merges the
object and apron records by print Z in `gcode_emit/layers/schedule/`.

`GCode.cpp:6616–6625,6155–6248` uses the apron boundary only when the
chunk contains no object or support layer. On a shared chunk, emit each
apron at its owning origin in print-object order before visiting model
extrusions (`GCode.cpp:6253–6287,7586–7588`). During the object visit, emit
that object's coincident band once. After visits, sweep the unvisited
bands and restore the origin (`GCode.cpp:7609–7616,8134–8159`). Reuse the
belt motion path and adapt `gcode_emit/layers/belt_brim.rs` and the chunk
loop to carry the owner with each band.

`Print.cpp:3223–3237,3878–3890` uses each placement's full brim extent for
object bounds and its lowest apron band for first-layer hull data. Apply
those lookups to each placement in `gcode_emit/footprint/`.

## Scope and verification

Extend `belt.rs::admit` to by-layer plates with one configured filament,
no support, and active outer-only brim. Additional brim types, support
coverage, mixed tools, and sequential placement are deferred. The old
single-plan behavior is replaced by per-placement plans for both existing
single-placement inputs and the new cases.

Use synthetic copies of a rectangular part with shared layers across the
belt, separated layers along the belt, a later apron on another copy's
object layer, and close neighbors whose brim bounds intersect the other
copy's slice. Require brim and wall extrusion and compare the complete
CLI G-code with Native in Official and Seeded modes.
