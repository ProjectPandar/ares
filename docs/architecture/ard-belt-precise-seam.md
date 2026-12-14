# ARD: precise-seam helpers on belt printers

Source: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths in source citations are relative to `src/libslic3r`.

## Decision

Remove the belt admission refusal for precise-seam volumes. Upstream has no
belt gate in the precise-seam path: `belt_printer` does not occur in
`GCode/PreciseSeam.cpp` or `GCode/SeamPlacer.cpp`. The belt rotation is part
of the sliced frame transform shared by every volume
(`BeltSliceStrategy.cpp:21-27` composes the rotation into `trafo` ahead of
per-volume slicing), and precise modifiers are sliced in that same frame
(`SeamPlacer.cpp:2131-2141` slices each strong and weak helper once per
object; collection is `PreciseSeam.cpp:535-566`). The belt post-slicing
adjustment touches layer Z only, not the intersection planes
(`PrintObjectSlice.cpp:960-970`).

The Ares destination already carries the belt transform to the helper
slicing: seam placement passes `belt_slice_transform()` (rotation plus lift)
into `precise_seam::modifier_slices`, which slices under
`object_transform.then(volume.transform())`. The change is therefore the
admission gate in `project_slice/capabilities.rs` only; no seam-placement
behavior changes.

## Included

- Strong precise-seam helpers (center/left/right) on belt printers, sliced
  in the belt-rotated frame exactly as regular volumes are.
- Weak helpers (enforced/blocked/neutral) through the same cache; the
  existing non-belt weak and strong parity behavior is unchanged.
- [Unused filament slots](belt-modifier-spare-slot.md) on one placement
  or by-layer copies of one object with one nozzle and one used filament.
- Verification: one committed belt fixture gains a precise-center modifier
  volume by an in-test archive edit, then slices against live upstream
  output in both parity lanes.

## Deferred

- Modifiers with spare slots on separate objects, by-object copies or
  copies with cutters, or with multiple nozzles or used filaments.
- Belt seam visibility, painted seams, and support seams are unchanged;
  only the precise-helper admission changes.
