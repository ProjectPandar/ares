# Variable layer height painted seam proximity distance

`SeamPlacer.cpp:374-381,739-961` classifies painted seam candidates with
`GlobalModelInfo::is_enforced` / `is_blocked`, which call
`AABBTreeIndirect::is_any_triangle_in_radius`
(`AABBTreeIndirect.hpp:827-854`). That function measures the squared distance
from the candidate point to the closest point on each triangle using
`closest_point_to_triangle` (`AABBTreeIndirect.hpp:480-526`) and compares it
with `flow_width²`.

Ares `project_slice/seam_placement/spatial/bvh/radius.rs` instead returned a
plane-projection distance `height * height / squared` for points projected
inside a triangle. On a horizontal painted face whose distance from the
candidate point is exactly the search radius, that division rounds differently
in f32 from the original closest-point subtraction. With `flow_width = 0.45`
and a variable-layer-height slice plane at `z = 0.45`, the painted bottom face
at `z = 0` lies on that radius; the wrong rounding marked extra Enforced
candidates on the outer wall loop, moving the seam away from the nearest
painted point. Fixed layer heights and other seam positions do not hit this
threshold on the witness.

The distance routine must port the original Ericson closest-point triangle
algorithm so the radius comparison has the same f32 behaviour. This changes
only proximity checks that lie on an exact distance threshold.
