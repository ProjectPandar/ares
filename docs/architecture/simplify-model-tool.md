# Simplify Model tool: browser worker, apply semantics and notices

Upstream boundary: `slic3r/GUI/Gizmos/GLGizmoSimplify.{cpp,hpp}` (`GLGizmoSimplify::on_render_input_window`,
`process`, `worker_finished`, `apply_simplify`, `add_simplify_suggestion_notification`), `ObjectList::simplify`,
`Plater::priv::can_simplify`, `Plater::clear_before_change_mesh`, `Plater::changed_mesh`,
`GUI_Factories.cpp::append_menu_item_simplify`, and `NotificationManager`'s simplify suggestion. The core mesh
collapse is the Slice 1 port of `libslic3r/QuadricEdgeCollapse.cpp::its_quadric_edge_collapse`.

## Placement and controls

- The object and part context menu gets **Simplify Model** when `can_simplify` holds: a selected object exists and
  the Simplify tool is not open. There is no toolbar button.
- The panel shows the volume name, the current triangle count, the two exclusive modes, and Apply / Cancel.
  Detail level has five positions: Extra high `1e-3`, High `1e-2`, Medium `0.1`, Low `0.5`, Extra low `1.0`.
  Decimate ratio is 0..100 %, default 50 %, and sets
  `wanted_count = round(triangles * (100 - ratio) / 100)` (<= 0 keeps all, >= 100 targets 0).
- The original `Configuration` starts at `max_error = 1.` while its static slider index shows Medium. We keep the
  result: the initial detail position is Extra low with error 1.0. Detail position, mode, error and Show wireframe
  persist between openings; the ratio resets to 50 % for every newly worked volume. In detail mode the shown
  triangle count and ratio follow the latest preview result.
- While a preview result is present, only the worked volume is replaced by the preview mesh in the viewport; all
  other volumes and objects stay visible. Show wireframe (off initially) draws the preview mesh's edges.
- Apply is disabled while the worker runs (tooltip "Unable to apply when processing preview") or before a result
  exists. Cancel is always enabled and closes the tool immediately.

## Separate short-lived worker

Simplification never runs in the main plater/slicer worker: a 10-30 s collapse would block slicing and could not
be cancelled. Each job creates a separate module Worker with its own WASM instance. The main thread compiles the
WASM module once and posts the `WebAssembly.Module` to the worker (structured clone; no rebuild). The job sends the
worked volume's vertices and triangle indices as transferred arrays plus the target count or error, receives
progress percentages and returns the simplified arrays by transfer. Cancel, a changed setting or another volume
terminates the worker at once and starts a new one when needed. There is no cancelling state and no
"Operation already cancelling..." text.

The WASM entry is `simplifyMesh(vertices, indices, triangle_count, max_error, on_progress)`, backed by the Slice 1
`its_quadric_edge_collapse`; progress comes from its status callback. The plater session keeps the apply entry
`applySimplifiedMesh(object, volume, vertices, indices, keepPainting)`. The browser application owns the worker lifecycle; the
main slicer worker only applies a finished mesh.

## Apply, painting and undo

- Apply takes one ordinary undo snapshot named `Simplify <volume name>`, not a tool snapshot.
- `keep_painting` (`GLGizmoSimplify.cpp:562-571`) is off by default. When off, `clear_before_change_mesh` runs on
  all volumes of the object: support, seam, colour and fuzzy-skin painting are cleared. When anything was painted,
  the web layer shows "Custom supports and color painting were removed before repairing." (the upstream
  notification text).
- When `keep_painting` is on, the worked volume calls `save_painting` before `set_mesh` and `restore_painting`
  after it. `save_painting` returns nothing for a non-model part or an empty mesh, so that volume's new mesh
  starts unpainted without remapping; other volumes keep their painting. A model part with a non-empty mesh keeps
  its painting remapped onto the simplified mesh through the shared `restore_painting` / `remap_painting` path.
- The worked volume gets the simplified mesh, without recentring: `set_mesh` replaces the local mesh, clears its
  painting, resets repair statistics (the upstream `TriangleMesh(its)` constructor zeroes
  `RepairedMeshErrors`), discards cached convex hulls and computes a new hull from the new vertices. The volume's
  transform, name, settings, cut data and `source.*` provenance stay. The object's Auto-Drop objects are ensured
  on the bed (`ensure_on_bed(false)`), plate membership stays, the object is marked edited so slicing uses the new
  mesh, and slice results are invalidated as for any mesh change.
- Saved 3MF writes the same `source_file`, `source_object_id`, `source_volume_id`, `source_offset_*` and unit
  attributes as before, and writes `mesh_stat` from the volume's current `RepairedMeshErrors` (all zeros after
  simplification). Saved `part id`s and `matrix` stay unchanged.
- Undo restores the pre-Apply model, painting, mesh statistics and plates from the same snapshot; redo returns the
  simplified mesh.

## Large-mesh suggestion

After loading, every object with exactly one volume and at least 1,000,000 triangles gets one notification:
"Processing model '%1%' with more than 1M triangles could be slow. It is highly recommended to simplify the
model." with a "Simplify model" link. The link selects the object and opens Simplify for it. The notice is removed
when the object is worked on (including opening Simplify), deleted, or the project is replaced.

## Tests

- Core session tests: applying a collapse result gives the same mesh bytes as `its_quadric_edge_collapse`; with
  `keep_painting` off all four painting types are cleared on every object volume; with it on the worked model
  part's four annotation maps equal the upstream probe (`save_painting`, `set_mesh`, `restore_painting`), other
  volumes keep their painting, non-model and empty-mesh worked volumes leave their new mesh unpainted, and a
  repeated-vertex triangle or zero target without a maximum error stays panic-free. Source, transform, name,
  settings and zero `mesh_stat` stay, and undo restores mesh and painting.
- Browser test: open from the context menu; preview count/ratio change with mode, ratio and detail level; Cancel
  and closing leave the model unchanged; Apply and undo; browser G-code of the simplified saved 3MF equals the
  Ares CLI and Native OrcaSlicer G-code from that saved mesh; suggestion notice on a generated 1M+ mesh; clicks
  elsewhere are handled while the separate worker runs.
