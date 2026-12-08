# Painted Tree Hybrid support on X/+30° belts with plate-only routing

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) projects
painted enforcers and blockers in the shared tree detector
(`src/libslic3r/Support/TreeSupport.cpp:1174–1178`). It subtracts expanded
blockers from detected overhangs, cantilevers, and sharp tails
(`:1254–1260`), then intersects the layer difference with projected
enforcers, expands the enforced contacts, removes the lower-layer
extrudable region, and appends them (`:1275–1282`). For plate-only routing,
the tree descent drops nodes that cannot reach the build plate
(`:2987–2995`). These are separate shared operations; paint state does not
select a different layout.

The Ares admission seam is
`crates/ares-core/src/project_slice/belt/painted_support.rs`. Extend the
existing painted Tree Hybrid admission to the one-placement X-axis +30°
configuration when `support_on_build_plate_only` is enabled. Keep the
existing single-filament, volume, annotation, brim, raft, enforced-layer,
rotation, and style guards. Do not add a fixture, facet, angle, or layout
exception. Reuse the existing non-Organic projection, blocker subtraction,
enforcer append, and plate-only drop paths.

## Verification

Use the one-part, one-placement `slim-shelf.3mf` saved project with automatic
Tree Hybrid support, X/+30° belt slicing, one configured and used PLA slot,
and plate-only routing. Compare complete ordered Native, CLI, and public API
G-code after removing only the generator banner in official and seeded
reference lanes. Run Native before Ares in each lane.

The witness covers blocker-only, enforcer-only, and mixed blocker/enforcer
paint. Keep the unpainted plate-only and support-off controls, plus the
existing model-landing blocker, enforcer, and mixed controls. The Native
plate-only witnesses must retain opposite-wing belt support and no shelf
interface. Ares must match complete Native G-code for every admitted case;
rejection of layouts outside the bounded predicate remains unchanged.
