# Web Fill bed with copies and instances

This slice exposes `fill_bed_with_copies` and `fill_bed_with_instances` through the web object
menu, using the core implementation from `docs/architecture/2026-12-22-plater-fill-bed.md`.
The upstream reference is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- **Object menu** (`src/slic3r/GUI/GUI_Factories.cpp:991-996`): a "Fill bed with copies" item
  is enabled by `Plater::can_increase_instances` and calls
  `Plater::fill_bed_with_copies`.
- **Instance submenu** (`src/slic3r/GUI/GUI_Factories.cpp:2306-2322`, item `:2319-2321`):
  "Fill bed with instances..." follows the Add/Remove/Set-number instance items and calls
  `Plater::fill_bed_with_instances`.
- **Enablement** (`src/slic3r/GUI/Plater.cpp:15106-15116`): `can_increase_instances` requires an
  idle worker, no active editing mode, a selected object in range, no selected cut object, and
  every selected object instance printable. A full bed is not a disablement; the fill action
  adds as many copies or instances as fit and may add zero.
- **Snapshot and placement** (`src/slic3r/GUI/Plater.cpp:19417-19433`,
  `FillBedJob.cpp:41-441`): both actions take the "Arrange" snapshot before installing the fill
  job; the job selects the target's holding plate, computes free bed cells, and appends
  instances or copied objects with fresh identities.

## Ares destination

- `web/app/src/state/fillBedOps.ts`: `fillBedWithCopies` and `fillBedWithInstances` read the
  current arrange settings or defaults, take the "Arrange" snapshot, call the WASM session
  operations, refresh the complete scene, preserve the target instance's plate, apply the
  layout, and report errors through `arrangeError` while discarding failed snapshots.
- `web/app/src/sidebar/ObjectMenuFillBed.tsx`: "Fill bed with copies" and
  "Fill bed with instances..." menu items with upstream titles.
- `web/app/src/sidebar/ObjectMenu.tsx`: places both items in the object/instance menu, disables
  them for slicing/arranging/orienting/loading, unprintable instances, and cut objects.
- `web/e2e/platerFillBedUi.spec.ts`: builds a 60 mm bed fixture from the existing printer
  project at test runtime, clicks both real menu actions, compares the resulting scene with an
  independent `PlaterSession` oracle (16 total instances and 16 copied objects), verifies
  undo/redo, and checks unprintable and full-bed enablement states.

## Included

- Copy fill appending named copied objects and instance fill extending the selected object's
  instance list, with fresh identities and plate membership matching core.
- Snapshot "Arrange", complete scene refresh after copies add objects, arranging error surface,
  and preserved target plate selection.
- Object-menu enablement matching the cited `can_increase_instances` conditions and upstream
  full-bed behavior.

## Deferred

- Fill-job progress, cancellation, and worker queue UI.
- Prime-tower obstacle handling and CloneDialog fill controls from the core fill-bed spec.
- Per-copy mesh previews beyond the normal scene refresh.
