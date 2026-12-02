# Object adaptive layer-height generation

## Source and destination

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
This adds the mesh-to-profile operation deferred by the
[object profile boundary](2026-10-08-object-layer-height-profile-boundary.md).
It does not change when slicing selects or consumes a stored profile.

| OrcaSlicer source | Rust destination |
| --- | --- |
| `src/libslic3r/SlicingAdaptive.cpp:58–102`; `Model.cpp:1690–1700`; `TriangleMesh.cpp:353–362` | Private facet preparation under `ares-core/src/project_slice/profile`: model parts, volume transforms then first instance, float vertices/normals, lexicographic Z spans. |
| `src/libslic3r/SlicingAdaptive.cpp:109–201` | Same owner: quality interpolation, current-facet scan, lookahead and both minimum-height checks. Preserve the arithmetic widths and strict comparisons. |
| `src/libslic3r/Slicing.cpp:35,319–416` | Same owner: fixed first layer, double Z accumulator, 0.04 mm height transition limit, explicit height-range precedence and uncompensated endpoint. |
| `src/slic3r/GUI/GLCanvas3D.cpp:338–355,795–802,854–859`; `src/libslic3r/PrintObject.cpp:4504–4555` | Core accepts a loaded `Project` and object index, and reuses resolved settings, object extruders, transformed height and `SlicingParameters`; no GUI code. |

## Public operation

`generate_adaptive_layer_height_profile(&Project, object_index: usize, quality: f32) -> Result<Vec<f64>, SliceError>`
returns the alternating Z and thickness values of
`layer_height_profile_adaptive`. The index is zero-based in `Project::objects()`.
Quality is finite and in `[0, 1]`, with `0.5` the upstream UI default
(`GLCanvas3D.cpp:410–413`, `GLCanvas3D.hpp:279`). The call validates its public
inputs and does not mutate the object or round the vector to the 3MF’s
six-decimal representation. It does not depend on a stored profile.

The primary scope is an upright project object on an ordinary FFF bed, including
model parts and their transforms in the upstream order. In an explicit range
selected by the generator, use its configured `layer_height` after the change
limit, at both inclusive endpoints. A selected range without a usable positive
height is not a defined advancing case and is not given an invented height.
The test meshes use no explicit ranges; independent comparisons of advanced
project/range configurations, transformed placements and belt-floor semantics
are deferred. Smoothing, painting, profile export, Plater mutations,
Web/WASM wiring and a CLI action are not included. Upstream’s disabled
horizontal-facet matching and Z gradation are not ported.

The existing `profile.rs::update_layer_height_profile` is the `PrintObject`
selection path, not a generator scaffold. Do not change its selection rules,
range fallback or `layers.rs::generate_layer_pairs`. The new public operation
stands beside it, and only an explicit caller invokes it.

## Public verification

Use an independently authored, closed, faceted dome in a synthetic one-object
3MF. Through the public operation, show that default and non-default quality
produce different actual nonuniform schedules, preserve the fixed first layer,
and terminate the profile at the known model top. Serialize each Ares vector
as an ordinal-keyed profile member; run Native `--slice 0` first on the same
bytes, then the Ares validated slicing API. Compare the complete ordered G-code
in both reference modes with the existing generator timestamp normalization.
Use the no-profile input as the fixed-height control. This checks consumption
of a generated profile, not independent generation by the CLI.

The stock Native CLI does not invoke this algorithm (`PrintObject.cpp:4604–4629`).
A GUI-written profile can be compared locally knot by knot at the archive’s
six-decimal precision (`Format/bbs_3mf.cpp:7946–7973`), but neither its project
nor its vectors belong in the repository. Analytic assertions exercise the
public data contract rather than private facet order or scan state.

## Profile smoothing

`Slicing.cpp:419–525` (`smooth_height_profile`) is the source for
`ares_core::smooth_layer_height_profile(&Project, object_index: usize, profile: &[f64], params: HeightProfileSmoothingParams) -> Result<Vec<f64>, SliceError>`.
It takes the same object and resolved slicing parameters as generation, does
not mutate the project, and returns unrounded alternating Z and height values.
Input pairs must have finite, nonnegative, nondecreasing Z and finite positive
heights; duplicate Z values can encode a step.

The layer editor draws separate Adaptive and Smooth buttons
(`GLCanvas3D.cpp:393–422`). Adaptive computes and stores the generated profile
(`:795–802`); Smooth passes the current profile and selected parameters to
`smooth_height_profile` and stores the result (`:805–812`). To reproduce an
Adaptive-then-Smooth edit, call generation first and pass its vector to
smoothing. The editor's `m_smooth_params` (`GLCanvas3D.hpp:280`) defaults to
`radius: 5, keep_min: false` (`Slicing.hpp:169–176`); its controls expose a
radius of 1–10 and a Keep min checkbox (`GLCanvas3D.cpp:424–458`). The core
clamps radius zero to one as Orca does, independently of the editor controls.

Preserve all Z knots and the first two pairs when the first layer is fixed.
Leave profiles with fewer than three remaining pairs unchanged. Otherwise,
apply six passes of Gaussian averaging over neighboring knots, limiting the
Z band to the radius in millimeters and biasing the weights toward thinner
layers. Clamp each averaged height to the configured limits, then limit it to
its input height for that pass when `keep_min` is set. Do not change profile
selection, layer generation, layer painting, or project persistence. Web/WASM
editor wiring remains separate.

Compare generation followed by default smoothing against a synthetic dome
project saved by the Native GUI: each Z and height must equal the archive's
six-decimal value (`Format/bbs_3mf.cpp:7946–7973`, `%f`). The original input and
GUI save are supplied to the test externally; neither the archive nor the
saved values are checked in. Separately, replay the Ares-smoothed profile
through the Ares slicing API and stock Native CLI in both reference modes,
with the unsmoothed profile as a control and the same ordered G-code comparison
as for generation. The CLI consumes the profile, not the smoothing action.

## Web variable layer height editor

The Prepare toolbar opens the editor for the selected model object. Selection
follows `GLCanvas3D.cpp:338–355,9613–9615`, so the profile belongs to the object
shared by its instances. Adaptive exposes quality from 0 to 1 with a default of
0.5 (`GLCanvas3D.cpp:394–419`, `GLCanvas3D.hpp:279`). Smooth exposes radius 1–10
with a default of 5 and an unchecked Keep min (`GLCanvas3D.cpp:421–458`,
`GLCanvas3D.hpp:280`, `Slicing.hpp:169–176`). It smooths the current effective
profile, initialized through the existing stored-profile and range selection
(`GLCanvas3D.cpp:805–822`). Reset clears the stored profile
(`GLCanvas3D.cpp:475–477,786–792`).

`Plater.cpp:8128–8130` routes the three events to actions that take undo
snapshots named `Variable layer height - Adaptive`,
`Variable layer height - Smooth all`, and `Variable layer height - Reset`
respectively (`GLCanvas3D.cpp:2301–2322`). The web plater records these before
replacing or clearing the profile. Like the background-process scheduling in
`GLCanvas3D.cpp:786–812` and `Plater.cpp:8078–8081`, the web edit invalidates
cached slice results. Slicing on demand uses the new profile.

`ares-wasm::PlaterSession` accepts edit parameters and returns knots as a
numeric array at the binding boundary. Its core plater session resolves the
same project and preset options as slicing, delegates to the existing core
operations, and keeps the stored vector in the model and its snapshots.
The worker passes the edit to that session. The slicing adapter replays the
profile by object identity alongside other model edits. The existing project
writer emits `Metadata/layer_heights_profile.txt` using the one-based model
object ordinal and six decimal places (`Format/bbs_3mf.cpp:7946–7978`).
Manual painting, the profile texture overlay, and layer-range export are deferred.

A desktop browser test opens a synthetic dome, saves after Adaptive and after
Smooth, and checks the persisted knots and the resulting G-code layer schedule.
It also checks that Reset removes the stored profile and that undo restores it.
Local runs can supply the original synthetic GUI input and the two GUI saves
for six-decimal comparisons of both steps.
