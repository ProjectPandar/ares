# Saved plate bounds on offset beds

## Native behaviour

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`OrcaSlicer.cpp:1902–1909,4350–4376,4453–4456,4701` gives the plate
list integer dimensions and the actual printable area. The dimensions
set the grid spacing. Each plate translates the shape by its grid
position and merges the points into its bounding box
(`slic3r/GUI/PartPlate.cpp:5142–5151,5187–5190,608–613,6047–6058`).

`get_plate_box()` calls `get_build_volume(false)`
(`PartPlate.hpp:600–601`, `PartPlate.cpp:5255–5273`). Its Z range runs
from zero to the integer plate height. All six faces move outward by
`BuildVolume::SceneEpsilon`, 0.0001 mm (`libslic3r/BuildVolume.hpp:110`,
`libslic3r.h:57`). The Snapmaker U1 bed starts at (0.5, 1), so an
instance within 0.00005 mm of the XY origin still misses the plate.

`reload_all_objects` chooses the first plate whose box intersects the
instance's transformed model-part hull bounds (`PartPlate.cpp:8690,
7490–7531,4619–4642`, `libslic3r/Model.cpp:1798–1812`). On each axis,
each minimum must be strictly less than the opposite maximum
(`libslic3r/BoundingBox.hpp:170–173`). Partial overlap counts. Touching
an expanded face does not. `PartPlate.cpp:8427–8454` and
`libslic3r/Format/bbs_3mf.cpp:8438,8575–8610` store only the assigned
pairs. The object and its build item survive even if the plate is empty.

## Rust scope

In `crates/ares-core/src/project/export/saved_presets/plates.rs`, replace
`assign_geometric`'s inclusive grid rectangle with the translated plate
box used by the plater. A grid rectangle can admit an object below the
bed minimum or omit one near the opposite edge. Preserve instance bounds,
first-match order and loaded labels. The change covers unsliced saved
exports with and without mesh repair. Arrangement, repair, selected-plate
import, slice admission and direct STL export keep their existing rules.

## Verification

Use live Native to arrange and save the tracked
`tests/parity/inspect-paint-tiny/tiny-cube.stl` with Snapmaker U1 0.4,
0.20 Standard and Generic PETG. Supply a Standard volume type for each
of the four nozzles. Re-export the same saved bytes through both CLIs
with arrangement disabled, once normally and once with `--repair`.
Compare every archive member in both parity modes. In particular,
`Metadata/model_settings.config` must retain the empty plate without
adding a `model_instance` for the cube.
