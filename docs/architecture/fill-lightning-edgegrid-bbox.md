# `FillLightning::Generator` `EdgeGrid` Undefined Bounding-Box Propagation and Recursive Tree Extents

## Upstream Source Boundary

- Upstream files:
  - `OrcaSlicer/src/libslic3r/Fill/Lightning/Generator.cpp`
  - `OrcaSlicer/src/libslic3r/Fill/Lightning/TreeNode.hpp`
  - `OrcaSlicer/src/libslic3r/EdgeGrid.cpp`
  - `OrcaSlicer/src/libslic3r/BoundingBox.cpp`
- Upstream functions:
  - `FillLightning::Generator::generateTrees` (`Generator.cpp:220-257`)
  - `FillLightning::Generator::generateTreesforSupport` (`Generator.cpp:269-306`)
  - `FillLightning::get_extents(const NodeSPtr&)` and `FillLightning::get_extents(const std::vector<NodeSPtr>&)` (`TreeNode.hpp:296-310`)
  - `EdgeGrid::Grid::create_from_m_contours` (`EdgeGrid.cpp:155-171`)
  - `BoundingBoxBase::merge` and `BoundingBoxBase::offset` (`BoundingBox.cpp:131-175, 209-214`)

## Rust Destination Boundary

- `crates/ares-core/src/fill/lightning/generator.rs`
  - `TreeBuilder::generate_trees` (shared by `Generator::new` and `Generator::for_support`)
  - `merge_locator_and_tree_bbox`

## Behavioral Gap

1. **Undefined `BoundingBox` propagation on empty top layers (`Generator.cpp:221-222, 244-252`):**
   - Upstream initializes `outlines_locator` with `get_extents(infill_outlines[top_layer_id]).inflated(SCALED_EPSILON)`. When the topmost layers contain no `stInternal`/`stInternalVoid` polygons (for example, solid top shells), `get_extents` returns an undefined `BoundingBox` (`defined == false`), `BoundingBoxBase::offset` (`BoundingBox.cpp:209-214`) preserves `defined == false`, and `EdgeGrid::Grid::create_from_m_contours` (`EdgeGrid.cpp:155-171`) never calls `m_bbox.merge(pt)` on empty contours, leaving `outlines_locator.bbox().defined == false`.
   - At each downward step, `Generator.cpp:245-246` only merges `outlines_locator.bbox()` into `below_outlines_bbox` when `outlines_locator_bbox.defined` is true.
   - `TreeBuilder::generate_trees` previously replaced `None` from `BoundingBox::from_polygons` with a defined `(0, 0)..(0, 0)` box and unconditionally merged `locator.bounds()` into `below_bbox`. Whenever the topmost non-empty sparse infill island did not contain object-local `(0, 0)` (asymmetric domes, shifted peaks, or upper islands narrowed off the origin by vertical shell thickness), `EdgeGrid`'s origin was pulled to `(-100, -100)`, shifting cell boundaries and altering `lineSegmentPolygonsIntersection` (`TreeNode.cpp:174-178`) during `reconnectRoots` and `realign`.

2. **Recursive tree extents (`TreeNode.hpp:296-310`):**
   - Upstream `Generator.cpp:248-249` merges `get_extents(current_lightning_layer.tree_roots).inflated(SCALED_EPSILON)`, which recursively traverses every node in each tree (`root_node->m_children` plus `root_node->getLocation()`).
   - `merge_locator_and_tree_bbox` previously merged only root coordinates (`t.borrow().p`), omitting descendant nodes.

## Included Upstream Behavior

- Track whether the `EdgeGrid` locator bounding box is defined (`Option<BoundingBox>`) across `TreeBuilder::generate_trees` so empty top layers stay undefined until a defined contour or tree bounding box appears, matching `Generator.cpp:221-252, 270-301` and `EdgeGrid.cpp:155-171`.
- Merge `outlines_locator.bounds()` into `below_bbox` only when the locator bounding box is defined.
- Recursively fold every node in every tree under `layer.tree_roots` when computing tree extents in `merge_locator_and_tree_bbox`, matching `TreeNode.hpp:296-310`.

## Deferred Adjacent Behavior

- `PrintObject::bridge_over_infill` lightning expansion (`lightning_expansion.rs`) and `DistanceField` / `Layer` / `TreeNode` algorithms are unchanged; no differential divergence was observed outside `TreeBuilder::generate_trees`.
