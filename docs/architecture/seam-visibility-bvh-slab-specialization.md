# Seam visibility BVH slab and radius traversal specialization

`SeamPlacer.cpp:150-225` casts the same 25 hemisphere rays against the global
triangle BVH (`AABBTreeIndirect.hpp` ray-box slab test) and samples nearby
visibility points through a 3-D KD tree. The accepted interoperability result
is unchanged; only the amount of work per ray and per radius query is reduced.

Ares `project_slice/seam_placement/spatial/bvh/ray.rs::conservative_near`
executed a generic axis loop with a NaN check for every node box test. The
specialized form:

- stores `Ray::has_zero_dir` once per ray and takes the unchecked
  `fast_axis::<AXIS>` specialization unless a zero or non-finite direction can
  produce `0 * inf = NaN`; the slow path keeps the original NaN handling;
- separates the three axis slab updates into monomorphized constant-axis
  operations and computes the f64 epsilon margin from the larger absolute
  interval endpoint directly.

The paired-node BVH layout (`spatial/bvh.rs`, `spatial/bvh/build.rs`) stores
siblings adjacently so both children are loaded from one branch offset; the KD
radius traversal (`spatial.rs`) specializes the axis component and carries
`radius_squared + KD_EPSILON` once per query. `radius.rs` keeps the closest
point triangle distance from the painted-proximity parity slice and uses the
paired-child indices only for tree traversal.

Part A of TODO 620 measured `conservative_near` at 57.1% of sampled
instructions on `crosshatch-ordering/target-zeronormal.3mf` and +3.3% total
instructions versus the accepted 8b baseline (`b43b8e8a9e` was the proposed
restoration). These changes restore that specialization without altering BVH
traversal order, hit selection, or visibility values; the painted-aligned-back,
variable-layer painted, and support probes keep their exact G-code.
