# Direct STL ground-face transforms

## Upstream boundary

OrcaSlicer 2.5.0 defines the three transform options in
`src/libslic3r/PrintConfig.cpp:13004–13030` and processes them in
`src/OrcaSlicer.cpp:5084–5132`.

- `--ground-largest-face` chooses the largest eligible convex-hull face.
- `--ground-face-normal=NX,NY,NZ` chooses the eligible face whose object-space outward normal has the greatest dot product with the normalized direction.
- `--ground-face-point=X,Y,Z` chooses the first eligible face whose object-space outline contains the point within the 0.01 mm tolerance.

The transform loop runs in command-line order. It builds candidate planes after
previous transforms, adds default instances, selects one plane per instance,
rotates that plane normal onto world `-Z`, and drops the instance so its lowest
point reaches `Z=0`. `--orient 1`, when present later in the transform order,
can replace this orientation. The selected normal and point are expressed in
object coordinates. Instance rotation, scale, and mirror are applied while
constructing and testing candidates, while the instance offset is preserved.

The candidate construction is `src/libslic3r/LayOnFace.cpp:21–150`.
`lay_on_face_planes` builds a convex hull from transformed model-part volumes,
groups adjacent facets whose normals differ by less than 0.001, transforms
outlines into a plane frame, removes inner outline points, and rejects faces
with area below 5 mm², a side below 1 mm, or an inner angle below 1°. Candidates
are sorted by descending area. `find_largest_plane` uses the descending list,
accepts faces within 0.1% of the largest area, and breaks ties by choosing the
face already pointing most downward. `find_plane_by_normal` uses the maximum
normal dot product. `find_plane_at_point` tests the transformed point against
each convex outline and accepts a point within 0.01 mm of the face plane. A
malformed vector, zero normal, or point with no matching face produces the
upstream invalid-parameter behavior. An object with no eligible face is left
unchanged. If every object misses a requested point, the command fails with the
invalid-parameter result.

`lay_on_face` in `src/libslic3r/LayOnFace.cpp:184–198` applies the inverse-
transpose normal rotation, preserves the instance offset, and moves only the
selected instance to bed contact. The half-turn case for an already upward
normal uses the X axis so the in-plane orientation remains deterministic.

## Scope

Add the three options to the direct STL CLI route that accepts `--slice` and
`--outputdir`. Keep the existing saved-project route and the assemble-specific
route outside this slice.

Reuse the existing Ares Lay on Face geometry and transform implementation in
`crates/ares-core/src/plater/lay_on_face.rs` and
`crates/ares-core/src/plater/session.rs`. Extend that implementation only where
needed to expose the upstream candidate selection operations and direct STL
model application. Do not create a second convex-hull or face-rotation
algorithm in the CLI layer.

The direct STL route must process these transforms in the same ordered phase as
Native. Each direct STL model receives default instances before face selection.
The CLI must apply the requested transform to every model instance, preserve
instance offsets, drop each changed instance independently, and pass the
resulting project through the existing arrangement and slice lifecycle.

Parse vectors as exactly three finite comma-separated numbers. Reject a zero
normal. Treat a point miss according to the upstream distinction between an
object with no eligible face and a run where every object misses the requested
point. Preserve the existing CLI result and diagnostic publication path.

Do not alter candidate thresholds, normal tolerance, area ordering, point
containment tolerance, tie-breaking, transform ordering, or no-face behavior.
Do not add automatic orientation, arbitrary triangle picking, GUI selection,
new placement heuristics, or a second face geometry implementation.

## Witnesses

Use the same fully closed rectangular prism in both official and seeded Native
and Ares lanes. The prism is 20 mm wide, 10 mm deep, and 40 mm tall, with its
longest faces initially vertical. Use valid explicit machine, process, and
filament presets and `--arrange 1` so the final slice produces G-code.

The baseline omits all ground-face flags. The first accepted behavioral matrix
also runs each of the three flags. Every flagged Native output changes from the
no-flag Native output from 200 layers to 50 layers in both lanes, and all Ares
runs reject the currently unsupported option before producing output.

Add discriminating face-selection cases for the implementation tests and
paired CLI witness:

- `--ground-face-normal=1,0,0` selects an end face whose area is 400 mm²,
  smaller than the 800 mm² side faces.
- `--ground-face-point=20,5,20` selects the matching 400 mm² end face by its
  object-space point.
- `--ground-largest-face` selects one of the 800 mm² side faces, using the
  downward-facing tie break when the two largest faces have equal area.

Compare Native and Ares exit status, diagnostics, result metadata, output
inventory, and complete `plate_1.gcode` after the established generator-banner
and volatile-timing normalization. Include controls for the omitted flag,
normal and point requests that miss every eligible face, and a zero normal.

## Verification boundary

The test module must remain under the existing direct STL parity test grouping.
It must cover both official and seeded Native lanes, valid success output, the
three selection modes, the no-flag control, a non-largest normal and point, and
invalid vector inputs. Tests must observe the public direct STL CLI behavior.

The implementation may reuse the accepted Lay on Face core behavior already
used by the Web/WASM plater API. It must not duplicate that geometry in a CLI
adapter or change the frozen parity test root.
