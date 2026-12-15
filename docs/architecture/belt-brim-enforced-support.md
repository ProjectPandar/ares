# Belt brim clearance for enforced support

## OrcaSlicer behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Print.hpp:506` counts a positive `enforce_support_layers`
as support even when `enable_support` is off. `PrintObject.cpp:998–1001`
generates the support for a multilayer object. `Print.cpp:3524–3537`
finishes support generation before building belt brims.

`BeltBrim.cpp:403–435` collects model obstacles from all instances. For the
brim's own print object, `belt_brim_obstacles` also collects the area covered
by the spacing of installed support fills, even on a support-only plane.
`PrintObject::get_support_layer_at_printz` (`PrintObject.cpp:1331–1336`)
selects the first support layer within the inclusive height interval.
Both object-layer bands and the apron prologue use half the layer height
on either side of the band (`BeltBrim.cpp:561–567,586–591`).
`belt_brim_band_paths` subtracts the obstacles from each clipped line
(`BeltBrim.cpp:364–366`).

## Rust boundary

In `crates/ares-core/src/project_slice/belt/brim/mod.rs`, `generate` passes
the owner's installed layers directly to `bands::Context`. Filtering them
again by `enable_support` lets brim lines cross enforced support and changes
filament use and time estimates. An empty slice already represents absent
support. Keep the existing layer lookup and clipping in `bands.rs`. Leave
support generation, belt admission, brim eligibility and fallback warnings
unchanged.

## Verification

Use Native to resave the three two-plate projects in
`tests/parity/belt-brim-fallback/`. They request Auto on both plates, only
the first, or only the second. The other plates inherit outer-only brim.
Each project combines a 2 mm brim with one enforced Grid support layer
on a 45° X belt and has general support disabled.

In both official and seeded runs, slice each save with selectors 1, 2 and 0
using Native and the Ares CLI. Compare the complete ordered G-code of every
selected plate, including both files for selector 0. Normalize only the
generator line.
