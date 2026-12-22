# Web Cut gizmo panel for multi-volume and multi-instance objects

This slice exposes the planar cut operations for multi-volume and multi-instance objects through
the web plater's Cut gizmo panel, using the core cut implementation from
`docs/architecture/2026-12-22-plater-cut-multi-volume.md`. The upstream reference is OrcaSlicer
v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- **Cut gizmo enablement** (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:1662-1678`):
  `on_is_activable` requires a selected object and `selection.is_single_full_instance()`, with
  the dowel exception for an already-cut single connector volume. `on_is_selectable` is outside
  simple mode.
- **Panel controls** (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2880-3075`): "Cut position" plane
  input (`render_move_center_input(Z)`), "Reset cutting plane", "After cut":, upper/lower
  "Keep", "Place on cut", "Flip", "Cut to parts", "Perform cut", and "Cancel". The initial
  plane is the selected instance bounding-box center, and placement/flip are mutually exclusive.
- **Execution and snapshot** (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3422`, `:3581-3598`):
  `can_perform_cut` requires a kept side; `perform_cut` takes the "Cut by Plane" snapshot,
  performs the cut, and resets the gizmo.
- **Application** (`src/slic3r/GUI/Plater.cpp:17129-17145`, `:19480-19504`): the source object
  is replaced by the cut result objects, with their plate and unprintable memberships
  preserved; the new objects are selected.
- **Shortcut** (`src/slic3r/GUI/GLCanvas3D.cpp:4220`, `GLGizmosManager.cpp:548-568`): the Cut
  shortcut opens or closes an activatable gizmo.

## Ares destination

- `web/app/src/state/cutOps.ts`: `cutAvailability` mirrors single-full-instance activation;
  `cutObject` and `cutObjectToParts` take the "Cut by Plane" snapshot, call the WASM cut
  binding, refresh the complete scene, select newly created objects, and discard failed
  snapshots.
- `web/app/src/viewport/CutPanel.tsx`, `web/app/src/viewport/cutPanel.css`: the planar cut
  controls, placement mapping to `CutPlacement`, "Cut to parts", error display, and cancel.
- `web/app/src/viewport/PlaterToolbar.tsx`, `web/app/src/viewport/ViewportView.tsx`,
  `web/app/src/viewport/gizmos.ts`: Cut mode in the gizmo toolbar, keyboard shortcut routing,
  panel mounting, and gizmo state.
- `web/e2e/platerCutUi.spec.ts`: real-app separate cut and cut-to-parts actions on
  multi-volume/multi-instance fixtures compared with the independent core oracle, undo/redo,
  and disabled states for volume rows and multiple selected parts.

## Included

- Planar separate cuts with upper/lower keep and placement/flip choices, plus Cut to parts.
- Placement of the panel at the initial selected-instance center, local reset, validation of
  numeric input, and panel error reporting.
- Full scene refresh, result selection, plate preservation, and undo/redo snapshots.
- Keyboard and toolbar activation use the same single-full-instance predicate.

## Deferred

- Interactive 3D plane handles, connectors, dowels, grooves, tongue-and-groove, and contour
  cut UI.
- Connector list and editing, connector color/error overlays, and progress/cancel callbacks.
- Cut-to-parts with explicit partial keep/placement choices beyond the upstream panel reset.
