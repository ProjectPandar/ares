# Build plate tilt in normal support

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
uses the configured plate slope in normal support contact detection.
`Support/SupportMaterial.cpp:1475–1518,1539–1560` translates the lower
polygons by the slope times the lower layer height before computing the
overhang. It uses the translated polygons for the threshold expansion and
both overhang differences. The original lower slices still feed the
separate lower-layer filtering operation.

Pass the slope from `project_slice/support_material/project/frame.rs`
through `project_slice/support_material/project.rs` into the existing
normal overhang detector. This replaces the zero slope for non-belt normal
support. Belt layer placement and tree support keep their current routing.

With normal automatic support enabled, the K1 cantilever prints support on
a level plate and no support at 25° Y tilt. Compare both inputs against
Native using the public slice API and CLI whole-output comparator.
