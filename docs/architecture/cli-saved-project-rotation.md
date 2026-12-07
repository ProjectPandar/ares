# Rotate a selected saved 3MF plate from the CLI

Support `--rotate DEGREES` (Z), `--rotate-x DEGREES` (X), and
`--rotate-y DEGREES` (Y) for `ares --slice N --outputdir DIR PROJECT.3mf`
when `N` is positive and an Orca/BBL project is sliced with its saved presets.
This changes the admitted objects' volume rotations and recenters their
volumes, not their saved instance poses. Omission does not rotate or recenter.

## Native source and order

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths in this section are relative to `src/`.

1. `libslic3r/PrintConfig.cpp:12984–13000` declares `rotate`, `rotate_x`,
   and `rotate_y` as `coFloat` transforms with default `0`.
   `libslic3r/Config.cpp:265–281` maps underscores to dashes.
   `DynamicConfig::read_cli` accepts separated and equals values, records
   each key at its first occurrence, and replaces the scalar on subsequent
   occurrences (`:1813–1820,1848–1855,1865–1872,1910–1917`).
   `OrcaSlicer.cpp:8203–8227` collects the supplied transform keys in that
   order. Defaults do not schedule operations; explicit zero does.
2. Loading the positive plate admits its objects before transforms
   (`OrcaSlicer.cpp:1757–1769`, `libslic3r/Format/bbs_3mf.cpp:2200–2222`).
   The `m_transforms` loop (`OrcaSlicer.cpp:4909`) dispatches each scheduled
   key as it appears. The Z, X, Y, and scale branches (`:5069–5083,5142–5153`)
   are not fixed execution phases: `--scale … --rotate-x …` schedules scale
   before X, while the reverse argv order schedules X before scale. The
   same rule applies among axes; repeated keys keep the first position and
   use the last scalar.
3. `ConfigOptionFloat` stores a `double`, and `opt_float` returns a reference
   to it (`libslic3r/Config.hpp:824,3047–3048`). Rotation passes the `double`
   to `Geometry::deg2rad`, which computes `PI * degrees / 180` at that
   precision (`libslic3r/Geometry.hpp:312–316`). Only the scale branch
   narrows to `float` (`OrcaSlicer.cpp:5143`); do not narrow a rotation angle
   through the scale path.
4. `ModelObject::rotate(double, Axis)` rotates each volume and then calls
   `center_around_origin()` before invalidating bounds
   (`libslic3r/Model.cpp:1958–1965`). `ModelVolume::rotate` adds the Euler
   angles extracted from the axis-angle rotation to the current volume
   Euler angles (`:3087–3101`). Rebuilding the rotation preserves the scale
   matrix and the offset (`libslic3r/Geometry.cpp:471–479,491–496`). This is
   not a world-space matrix multiply on a saved instance. Then compute the
   full transformed raw volume bounds, including modifiers by default,
   and subtract their center from all volume offsets
   (`libslic3r/Model.hpp:518,523`, `libslic3r/Model.cpp:1751–1757,1883–1894,1938–1946`).
5. The `arrange` transform records the packing decision
   (`OrcaSlicer.cpp:5051–5066`); the plate ID check and optional packing
   follow the transforms (`:5291–5296,5619–5622,5814–5847,6011–6012`).
   The slice action uses the resulting model (`:6441–6445,6468–6477,6522–6532`).
   Rotation alone does not arrange. `--ensure-on-bed` is off by default
   and separately applied later (`libslic3r/PrintConfig.cpp:12946–12949`,
   `OrcaSlicer.cpp:6275–6281`). The rotation path does not drop the objects.

## Rust destination

Accept a signed scalar in split or equals form on the same retained-preset
route as [saved-project scale](cli-saved-project-scale.md). Keep omission
separate from explicit zero; a repeated valid value for one axis applies
once, using the last value. Keep degrees and radians at `f64` precision and
reject nonfinite angles without publishing G-code. Exact invalid-value
diagnostics are deferred.

Carry the explicit axis and angle from `crates/ares-cli/src/direct_project.rs`
through `project_slice/streaming.rs::slice_cli_project_to_sink`. After saved
config admission in `project_slice/state.rs`, prepare the selected import
scope before changing volume transforms. Use the existing volume affine
rotation helpers in `plater/transformation.rs` and the object-space bounds
and recentering behavior above. Do not call the plater orientation operation
that also moves instances to bed. Preserve meshes, annotations, instance
transforms, and plate membership. Hand the resulting model to the existing
optional selected-plate packer and final plate projection. Leave archive
loading, result reporting, and G-code publication on the existing path.

This slice covers one rotation axis per invocation. Combined scale and
rotation or multi-axis invocations are deferred; do not accept a combination
by applying its keys in a fixed order. Other deferred routes: all plates,
replacement/refresh, STL, export, separate `slice`, and GUI/WASM. Explicit
grounding and other transforms remain out of scope.

## Public verification

Use a saved Orca/BBL project with stock Snapmaker U1 presets and the synthetic
notched prism from [saved-project scale](cli-saved-project-scale.md#verification).
Keep the off-center pose and plate membership. Run the same saved bytes with
`--slice 1 --outputdir out` for each engine in the official and seeded lanes.

| Added option | Native XY footprint | Native layers | Comparison to Native omission |
| --- | --- | --- | --- |
| Omitted | 28×12 mm | 10 | Control |
| `--rotate 0`, `--rotate-x 0`, `--rotate-y 0` (separate invocations) | 28×12 mm | 10 | Whole normalized stream equal for this fixture |
| `--rotate 90` | 12×28 mm | 10 | First difference: object polygon |
| `--rotate-x 90` | 28×2 mm | 35 | First difference: layer count |
| `--rotate-y 90` | 2×12 mm | 75 | First difference: layer count |

Require process and report success, `plate_index: 1`, center `(66,66)`,
and whole ordered `plate_1.gcode` equality between engines with the existing
producer and vendor timestamp normalization. Explicit zero reproduces the
control on this fixture; it still schedules recentering. Before the change,
each of the six explicit invocations fails at Ares argv with exit `2` and
publishes no result JSON or G-code. Omission already matches Native.
Register coverage in an existing parity child module and do not commit
Native outputs.
