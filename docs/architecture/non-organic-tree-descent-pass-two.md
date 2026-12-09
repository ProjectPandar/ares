# Non-Organic tree descent pass-two results

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Support/TreeSupport.cpp`, `TreeSupport::drop_nodes`.

## Ordered descent

After the first-pass merge for a group, evaluate each node against the
post-merge validity state. `PendingNode` and `PassTwoResult` (`:3158–3183`)
record the outcomes without changing which neighbours are valid. In particular,
a cut parent link records invalidation (`:3237–3241`); another node can still
use that neighbour for convergence during the same pass (`:3245–3286`). A
buried node records either invalidation or an unsupported leaf (`:3219–3235`).

Port this split to `crates/ares-core/src/project_slice/support_material/tree/non_organic/dropping.rs`.
Replace the inline child creation, unsupported-leaf insertion and validity
writes with per-node results. After evaluating the entire group, apply those
results in group order, following `:3382–3400`: create and append pending
children in their recorded order, enqueue unsupported leaves at the front,
and apply parent invalidation. The first-pass merge, group order and
layer-end pruning in `non_organic/drop_nodes.rs` remain unchanged. Keep Rust
evaluation sequential; parity requires the same read and apply phases, not
Native's thread scheduling.

Polygon results can contain several children. Preserve their clipped
contours and zero maximum move (`:3191–3216`), and preserve the radius clamp
and move-distance calculation for circle children (`:3359–3374,3384–3395`).
A belt landing still marks the parent as not reaching the build plate and
creates no child for the landed footprint (`:3198–3203,3351–3357`); another
polygon from the same parent can still descend. Do not change contact
selection, MST construction, steering arithmetic, floor geometry, support
admission or Organic descent.

## Public witness

`hybrid_lands_on_the_belt_shelf_with_a_painted_blocker` exercises the shared
pass via an X/+30° Hybrid model landing with one painted blocker. Use its
existing ordered whole-G-code comparisons of the CLI and public slicing API
against Native in the official and seeded lanes. Ignore only the generator
banner; do not substitute node traces or support-move counts for that
comparison.
