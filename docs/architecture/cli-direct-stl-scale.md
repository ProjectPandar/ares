# Scale a direct STL from the CLI

Support `--scale FACTOR` for `ares --slice 0 --outputdir DIR` with one
positional STL, explicit `--load-settings` and `--load-filaments`, and the
existing direct slice output. Unit scale preserves the imported pose. A
positive non-unit factor scales the volume before Auto Orient and final
arrangement. `--arrange 0` skips packing and still applies the scale.

## OrcaSlicer behavior

References are to v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`src/libslic3r/PrintConfig.cpp:13030–13034` declares `scale` as a float
transform with default `1`. `src/OrcaSlicer.cpp:8203–8227` collects explicit
transform keys. `src/libslic3r/Config.cpp:1813–1820,1848–1855,1865–1872,1910–1917`
accepts separated and equals forms and keeps the last scalar at the first
occurrence of the key.

The CLI grounds the imported STL before the transform loop
(`src/OrcaSlicer.cpp:1969–1978,4909`). The scale action narrows the ratio to
`float`, checks positivity, and calls `ModelObject::scale` (`:5142–5152`).
`src/libslic3r/Model.hpp:525–527` expands the scalar across all three axes.
`src/libslic3r/Model.cpp:1950–1956,3054–3057` multiplies the volume scaling
factors, preserves the offsets and instance transforms, and invalidates the
object bounds. `src/OrcaSlicer.cpp:4973–5003,5267–5286` records orientation
eligibility and runs Auto Orient after the transform loop in either argument
order. Final arrangement follows at `:5343–5346,5619,6011–6012`.

## Ares integration

Extend the shared top-level `--scale` handling introduced for selected saved
3MF plates in `cli-saved-project-scale.md` (`0cf3fd57d1`, implemented by
`018e18818a`). Reuse the transform argument parser in
`crates/ares-cli/src/args/` and dispatch its parsed scale item to the direct
single-STL slice route. Both syntaxes resolve to the
same scalar, repetition uses the last value once, and omission schedules no
scale action. Use the shared factor narrowing and finite-positive validation
from the saved route. Exact invalid-argument diagnostics and precedence are
deferred.

In `crates/ares-cli/src/direct_stl.rs`, pass the parsed factor to the model
owned by `ImportedStl` in `crates/ares-core/src/project/domain/stl_units.rs`.
Use the existing volume scaling operation in
`crates/ares-core/src/plater/transformation.rs::scale_volume` on the imported
volume transform. Keep the mesh coordinates, volume offset, and imported
instance translation intact through this operation. Supply the transformed
model to the existing loaded-preset slice path, which runs the CLI object
orienter when requested and performs final placement. Publish the slice
through the existing report and G-code paths.

Deferred scope includes multi-input jobs, scaling with explicit rotation,
ground-face selection or unit conversion, scale-to-fit, other input formats,
exports, the `slice` subcommand, and GUI/WASM actions.

## Verification

Use the asymmetric tetrahedron from `cli-direct-stl-orient.md` with stock
Ender-3 presets, a bed centered at the origin, and an explicit `no_brim`
process override. Slice with `--arrange 0 --slice 0 --outputdir out`.

| Transform arguments | Native layers | Final printed Z (mm) |
| --- | ---: | ---: |
| Omitted | 81 | 16.2 |
| `--scale 1` | 81 | 16.2 |
| `--scale 1.5` | 102 | 20.4 |
| `--orient 1` | 30 | 6 |
| `--scale 1.5 --orient 1` | 45 | 9 |

Run the same arguments and input bytes against Ares and both Native lanes.
Compare exit status, output inventory, the report with the existing timing
normalization, and complete ordered G-code with the existing producer-line
normalization. Require successful publication of `plate_1.gcode` and
`result.json`. Verify that Native unit scale equals omission, non-unit scale
changes the omitted stream, and scaled orientation changes the orient-only
stream.
