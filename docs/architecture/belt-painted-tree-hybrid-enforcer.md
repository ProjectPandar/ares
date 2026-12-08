# Enforcer paint with Automatic Tree Hybrid support on belts

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) projects
painted enforcers and blockers in the shared tree detector
(`src/libslic3r/Support/TreeSupport.cpp:1174–1178`). Enforcers are intersected
with the layer difference, expanded, and appended as enforced overhangs before
non-Organic Hybrid generation (`TreeSupport.cpp:1275–1282`). The saved facet
state is selected by the support painter's left button
(`src/slic3r/GUI/Gizmos/GLGizmoPainterBase.hpp:256,
GLGizmoPainterBase.cpp:805`) and serialized as `paint_supports` by
`src/libslic3r/Format/bbs_3mf.cpp:7763–7766`.

Ares already carries enforcer polygons through
`support_material/tree/non_organic/generation.rs:80–91` and
`tree/overhangs/finalize.rs:65–88`. The admission seam is
`project_slice/belt/painted_support.rs`; its model-landing Hybrid arm admits
the already-supported one-placement X/+30° configuration, but its final
paint-state predicate currently admits only blockers for tree styles outside
the explicit Organic arm. Port the general enforcer state through that seam,
without identifying the fixture or changing projection, overhang selection,
or descent geometry.

## Scope and invariants

Admit enforcer-only paint under the existing X-axis +30° automatic Tree
Hybrid model-landing predicate for one configured and used filament, one
printable object and placement, and the existing brim, raft, enforced-layer,
volume, and annotation guards. This admission is independent of which
facets are painted. Preserve blocker-only, unpainted, and support-off
behavior. Mixed paint, enforcers in other layouts, and painted X/+30°
plate-only Hybrid are outside this change.

## Witness

`crates/ares-cli/tests/orca_parity/belt_print/model_landing/painted.rs` adds a
whole ordered G-code witness using a single X/+30° Hybrid model landing with
one facet painted as an enforcer. It compares Native, CLI, and public Rust API
output after removing only the generator banner. The test keeps an unpainted
model-landing control and a support-off control, and uses the same paint
with build-plate-only routing as a Native-only contact control. Native runs
first in each reference lane; the admitted Ares comparisons must match the
complete normalized G-code, not only support move counts.
