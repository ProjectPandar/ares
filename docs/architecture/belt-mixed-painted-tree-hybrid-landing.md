# Mixed blocker and enforcer paint on Tree Hybrid model landings

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
projects both paint states in the tree overhang detector
(`src/libslic3r/Support/TreeSupport.cpp:1174–1178`). It subtracts the union
of the expanded blockers from detected overhangs, cantilevers, and sharp
tails (`:1254–1260`). Later, for each layer with a lower neighbor, it
intersects the layer difference with the enforcer projection, expands the
result, removes the lower layer, and appends the enforced contacts
(`:1275–1282`). The two operations run independently in that order.

Ares already carries both projections through
`support_material/tree/non_organic/generation.rs` into
`support_material/tree/overhangs/finalize.rs::finalize_layer`, which subtracts
blockers before appending enforcer contacts. In
`project_slice/belt/painted_support.rs::admits`, extend the existing
X/+30° automatic Tree Hybrid model-landing predicate to admit both states
on the same model. Reuse the existing operations and ordering for any
painted facets within the one-placement, single-filament, volume, brim,
raft, enforced-layer and annotation restrictions.

## Verification

On the X/+30° Hybrid shelf, paint one facet as a blocker and the other as
an enforcer. Also swap their assignments. Compare complete ordered Native,
CLI, and public Rust API G-code after removing only the generator banner.
Retain four single-facet controls (both states on each facet), the
unpainted model landing, and the mixed-painted support-off project. Run
Native before the Ares comparisons in each reference lane. Both mixed
landings must retain shelf interface and opposite-wing base extrusion;
removing either state must change support motion in the primary witness.
Use the primary paint with build-plate-only routing as a Native contact
control: it has opposite-wing base extrusion but no shelf interface.
