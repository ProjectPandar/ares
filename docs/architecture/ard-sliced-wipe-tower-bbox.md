# Wipe tower bounds in sliced plate JSON

Write `0.0` for the wipe tower's `area` and `layer_height`. In OrcaSlicer
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `OrcaSlicer.cpp:8027–8040`
creates a `BBoxData` and sets only its name, ID and coordinates. The two
floats lack initializers in `libslic3r/GCode/ThumbnailData.hpp:49–58`.
`ThumbnailData.cpp:10–16,28–43` reads both during serialization. This is
undefined behavior. The observed values repeated the preceding object's
area and layer height. Copying those values would tie tower metadata to
an unrelated object's position in the list.

## Geometry

`Print.cpp:4467–4500` builds the first four corners from the generated
bounds and rib offset, then adds cone points. It rotates and places the
points before scaling them. `OrcaSlicer.cpp:8011–8043` writes the print
objects first. When the tower has corners, it appends `wipe_tower` with
ID 1000 plus the current plate index. It takes corners zero and two in
order, unscales them and subtracts the plate origin.

A rotation can reverse an axis. Keep the endpoints in the tower record.
Only boxes with both minima strictly below their maxima contribute to
`bbox_all` (`BoundingBox.hpp:25–26`, `BoundingBox.cpp:99–111`).
`Format/bbs_3mf.cpp:6658–6667,7045–7057` writes the compact JSON member.

## Rust boundary and verification

In `ares-core`, reuse the corners in `project_slice/gcode_emit/orchestration.rs`.
Pass the optional tower ID and bounds through `ArchivePlate` and
`SlicedArchive` to `project/export/xml/plate.rs`. Preserve existing object
footprints and tower planning.

Resave tracked projects with the Native CLI before slicing. Compare stable
reports, the final tower's name, ID and ordered coordinates, and `bbox_all`
on ordinary, sequential and rotated plates. Exclude the two uninitialized
floats from Native comparisons. Compare the complete JSON member on a
plate without a tower.
