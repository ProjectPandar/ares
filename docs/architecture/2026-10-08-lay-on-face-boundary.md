# ARD: Lay on Face geometry and Plater boundary

Date: 2026-10-08. Status: proposed.

## Source owner and destination

Port the pinned OrcaSlicer v2.5.0 `libslic3r` Lay on Face boundary at
`OrcaSlicer/src/libslic3r/LayOnFace.cpp:21`, specifically
`lay_on_face_planes`, into the public geometry/model API owned by
`crates/ares-core`. Preserve the upstream convex-hull construction, normal
flood grouping, candidate filters, floating-point operations, and descending
area ordering. The Web/WASM adapter owns GUI glue corresponding to
`GLGizmoFlatten.cpp:43,173`, `Selection.cpp:1447`, and
`GLCanvas3D.cpp:5819`; it does not create a second geometry algorithm.

## Included behavior

- Build candidate planes from model-part volume convex hulls after volume
  transforms, merge and 3-D convex-hull them, then group adjacent facets by
  upstream normal tolerance.
- Transform outlines and normals using the instance transform and its inverse
  transpose, convex-hull the plane outline, reject the upstream minimum side,
  area, and angle cases, and return candidates in the exact upstream sort order.
- Expose the first 254 prepared candidates to the editable Web viewport for a
  single full instance. Keep native candidate display preparation separate from
  candidate geometry: shrink, round, lift, map back, and pick the grouped
  candidate normal.
- Apply the selected candidate with the upstream inverse-transpose normal
  rotation, preserve the instance offset, translate only the selected instance
  to bed contact even if it was sunk, and record one undo snapshot.

## Deferred behavior

Partial-volume selections, multiple-object or multiple-instance selection,
automatic orientation, arbitrary triangle picking, other gizmos, and any
ranking or placement improvement not present in the cited Orca sources are
outside this slice. The Web core remains rendering-neutral and the browser
owns only rendering, input, and session calls.

## Verification boundary

The public Rust test observes candidate geometry and transform behavior through
the public Ares interface using a synthetic tilted multipart model. The Web
browser test observes exact toolbar eligibility, candidate interaction, bed
contact, multi-instance isolation, and one-step undo. Native-sliced output of
the GUI-equivalent placed instance is compared byte-for-byte in official and
seeded lanes; no new Native probe or oracle rebuild is introduced.
