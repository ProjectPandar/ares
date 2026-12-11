# Native split to objects and split to parts

This specification ports the model-data behavior behind OrcaSlicer’s Split to objects and Split to parts actions. The source boundary is OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

Split to objects enters `Plater::priv::split_object` at `Plater.cpp:10987-11045`.

1. The plater clones the model so `ModelObject::split` can append temporary objects without duplicating them during reload (`Plater.cpp:10992-10999`).
2. `ModelObject::split` separates disconnected solid shells for a single-volume object. For a multi-volume object it turns each model volume into one result object (`Model.cpp:2220-2347`).
3. The split implementation assigns result names, copies object and volume configuration, copies instances, moves each volume offset into the instance transform, updates assembly transforms, clears the volume offset, and resets source metadata (`Model.cpp:2286-2344`).
4. The original object is removed. Native reloads all result objects in one call so placement does not run after each result (`Plater.cpp:11030-11035`).
5. The default auto-drop path calls `ensure_on_bed(false)` for every result (`Plater.cpp:10382-10390`).
6. Printable-state refresh and selection of the new objects update GUI state only (`Plater.cpp:11037-11043`).

Split to parts enters `Plater::priv::split_volume` at `Plater.cpp:11047-11050`, then `ObjectList::split` at `GUI_ObjectList.cpp:3075-3128`.

1. The selected volume must be splittable. Native derives the filament count from the printer configuration and calls `ModelVolume::split` (`GUI_ObjectList.cpp:3082-3095`).
2. `ModelVolume::split` separates disconnected shells, keeps the first shell in the original volume, appends later shells to the same object, resets source metadata, moves the original volume offset into each result volume, assigns suffixed names, preserves the source extruder, and clears future splittability (`Model.cpp:2962-3027`).
3. The object list then rebuilds volume-tree children, clears `input_file`, and sends GUI notifications (`GUI_ObjectList.cpp:3101-3128`). Tree, cursor, snapshot, expansion, and notification work do not change model, archive, or slicing data.

The standalone oracle is [`tools/chain-probe/split.cpp`](../../tools/chain-probe/split.cpp). It stores the result with `store_bbs_3mf`, reloads it, and slices each resulting object or volume through a normal `libslic3r Print`. [`tools/chain-probe/split-fixture.py`](../../tools/chain-probe/split-fixture.py) creates the required one-object, one-volume fixture with three disconnected closed shells.

## Rust destination

The implementation belongs in the project domain and plater session layers.

- A project-domain split module owns mesh component extraction, result naming, metadata copying, instance and volume transform conversion, fresh object and volume IDs, source reset behavior, and object replacement.
- The object operation returns one `ProjectObject` per disconnected shell for a single-volume object. A multi-volume object follows Native’s multi-volume branch and produces one result object per model volume.
- The parts operation retains one `ProjectObject` and appends one `ProjectVolume` per disconnected shell.
- Both operations preserve model volume type, source model path, region overrides, object overrides, layer configuration, instance transforms, printable state, and imported instance identities where the domain model represents them.
- Result volumes use centered component meshes with the original volume transform represented in the result instance or volume transform according to the Native branch. The resulting placement is then grounded with the same `ensure_on_bed(false)` semantics used by split to objects.
- IDs are allocated above the existing object and volume IDs. Replacement updates model order and every plate’s object-instance keys.
- A single solid component is reported as unsplittable for the corresponding action. Modifier, negative, text, and SVG volumes remain deferred until a separate Native witness establishes their behavior.

`PlaterSession` exposes the model operations through two explicit session actions.

- `splitToObjects(object)` replaces the selected object with its result objects and updates plate membership.
- `splitToParts(object, volume)` mutates the selected object’s volume list and updates the volume topology.

Both methods return the edited `PlaterLayout`, mark the session stale for slicing, and return `InvalidInput` for missing indices, unsupported volume types, multiple-instance selection where the Native action is not defined, or a mesh that does not produce multiple components.

## WASM and web destination

The WASM `PlaterSession` binding adds `splitToObjects` and `splitToParts` methods beside the existing cut bindings. The worker protocol carries the action and indices into the Rust session. The public TypeScript declaration exposes the same methods and their `Promise<PlaterLayout>` results.

The web plater toolbar enables both existing split entries when the session is idle and the current selection satisfies the Native action preconditions. The toolbar action sends the corresponding session method, refreshes the scene and plate state from the returned layout, and marks any prior slice result stale. The existing toolbar labels and icons remain the user-facing names.

The parity tests use the public Ares API to compare post-action object and volume counts, names, instance and volume transforms, mesh hashes, archive topology, and whole G-code for every resulting object against the source probe in both official and seeded lanes. Split to parts keeps the scene/topology assertions; its whole-object G-code assertion is deferred to the seam gap below.

## Known gap: seam rotation on multi-island layers

On the committed fixture (three side-by-side shells, `seam_position = aligned`), the Split-to-parts whole-object G-code diverges from Native at the third island of layer 1, although lines 1-365 match: line 366 travel Ares `G1 X146.96 Y136.453 Z.65 F30000` vs Native `G1 X145.031 Y141.868 Z.65 F30000`, and the island inner-wall loop start Ares `(139.606,142.106)` vs Native `(131.394,142.106)` (same cyclic loop, different rotation). Ares unsplit and split-to-parts slices produce identical layer-1 starts, so the divergence is split-independent seam-placement parity: Native scores candidates with visibility penalties (`pick_nearest_seam_point_index`, `GCode/SeamPlacer.cpp:1352`, called from `place_seam` at `:2375-2379`, otherwise the precomputed `perimeter.seam_index`), while Ares aligns loops in `alignment::align` and projects unpenalized at emit (`place_nearest_projection`). Isolated single-island G-code (Split to objects) matches exactly. The seam slice adds this fixture's parts G-code assertion when it lands.

## Deferred scope

- GUI-only tree selection, snapshots, busy cursors, expansion, and notifications.
- PartSelection contour reassignment.
- Painted facets and paint remapping.
- Modifier, negative, text, SVG, and connector volumes.
- Multiple instances and partial-instance selection.
- Merge and undo behavior.
- Automatic arrangement beyond Native’s split reload and `ensure_on_bed(false)` path.
- Oracle image changes beyond the requested split probe wiring. The source probe is the authority for this slice, while the existing Native GUI startup failure remains recorded as a separate limitation.
