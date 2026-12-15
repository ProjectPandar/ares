# Empty local hulls in print volume checks

OrcaSlicer 2.5.0 checks each model part's local convex hull before
composing the volume and instance transforms. If any axis of the hull's
bounding box has zero extent, the part contributes neither an inside nor
an outside flag (`ModelInstance::calc_print_volume_state` in
`Model.cpp:3973–3993`). A failed hull construction can leave an empty
mesh (`Model.cpp:2811–2814`, `TriangleMesh.cpp:515–520,1358–1384`).
The skipped part cannot disqualify a printable sibling. An instance with
no contributing parts is fully outside (`Model.cpp:4030–4031`).

Only inside instances count toward admission (`Model.cpp:839–848,
2548–2562`). A zero count ends slicing before print application
(`OrcaSlicer.cpp:6558–6573,6986`). A part with a nonempty hull can pass
this check and still produce no layers (`PrintObjectSlice.cpp:958–960`).

In `ares-core/src/project_slice/state/print_volume.rs`, apply the local
hull check in `calc_print_volume_state` before transforming mesh vertices.
Use the existing three-dimensional hull builder on local single-precision
coordinates. Test for exact zero extent. Preserve the existing containment
checks for contributing parts, the instance aggregation and the CLI error
paths. Repair policy and Qhull diagnostic output are outside this change.

## Verification

Resave the arrange-hull projects `duplicate-minimal.3mf` and
`duplicate-original.3mf` with the live Native CLI. Slice plate one with
and without repair. The first project has an empty hull and must report
-50. The second has the same local mesh bounds and placement but retains
a hull. It reaches the no-layers diagnostic and reports -100. Compare
process status, reports apart from elapsed times, output inventory and
both streams. Account separately for the existing Qhull warnings on the
second project.
