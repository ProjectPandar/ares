# Auto Orient for direct two-STL slicing

Extend the direct G-code slice route with explicit machine, process, and
filament presets to accept `--orient 0` and `--orient 1` with two STL inputs.
Omission and `--orient 0` give the same result. `--orient 1` orients each
imported object before final arrangement when arrangement is enabled.

## Native dispatch and order

References use OrcaSlicer 2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. The CLI combines the input models
into one model with separate objects and adds default instances
(`src/OrcaSlicer.cpp:4038–4057`). The `orient` transform handler records
eligibility for each object (`OrcaSlicer.cpp:4973–5003`). After the transform
loop, the CLI calls the FFF `orientation::orient(ModelObject*)` overload on
each eligible object (`OrcaSlicer.cpp:5268–5288`). The overload scores and
rotates that object's mesh and ensures bed contact
(`src/libslic3r/Orient.cpp:625–636`). The final arrangement branch starts at
`OrcaSlicer.cpp:5619` and calls `arrangement::arrange` at line 6011.

## Ares admission and reuse

The admission predicate `supports_slice_orientation` in
`crates/ares-cli/src/direct_stl/orient.rs:18–26` matches a one-element STL
input list. A two-input list falls through `check_scope` to the
`--export-3mf` prerequisite. Extend that predicate to cover two STL inputs
under the existing [direct STL slice requirements](cli-direct-stl-orient.md).

The direct multi-STL path already builds a project of separate objects with
`Project::from_cli_stl_models` in `crates/ares-core/src/project_slice/cli_stl.rs`.
It carries `LoadSettingsSliceRequest::orient` into
`project_slice/profile_entry.rs::load_profile_slice`, which invokes
`apply_cli_orientation` before `arrange_cli_stl`. Reuse that path so each
object is scored independently and the arranger receives the resulting
footprints.

## Witness and controls

Use two closed tetrahedra with the following vertices in millimeters.

| Input | Vertices |
| --- | --- |
| `first.stl` | `(0,0,0)`, `(11,0,0)`, `(1,7,0)`, `(2,1,17)` |
| `second.stl` | `(0,0,0)`, `(13,0,0)`, `(1,9,0)`, `(3,2,24)` |

Use explicit Ender-3 machine, process, and filament presets with
`--slice 0 --arrange 1 --outputdir out`. Run the `--orient 1` witness and the
omitted and `--orient 0` controls in official and seeded lanes. Native
produces the same ordered stream for both controls, with 115 layers and a
24.00 mm maximum Z. The witness produces 37 layers and a 7.60 mm maximum Z.
The highest layer that prints `first.stl` moves from Z16.20 to Z6.00 and the
highest for `second.stl` moves from Z23.00 to Z7.40.

For every case, compare success status, output inventory (`plate_1.gcode`
and `result.json`), the complete report with existing timing normalization,
and the complete ordered G-code with existing generator normalization.
