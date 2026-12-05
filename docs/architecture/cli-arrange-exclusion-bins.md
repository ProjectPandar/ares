# Fixed exclusion regions in CLI global arrangement

Status: specification only. Ares baseline: `a81b262778da8ff56e0d3d98412350d4f09510d3`.
Native oracle: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Native boundary and Rust destination

In the global branch (`duplicate_count == 0 && plate_to_slice == 0`),
`src/OrcaSlicer.cpp:5688–5727` calls `PartPlateList::preprocess_exclude_areas`
without a plate count. `src/slic3r/GUI/PartPlate.hpp:1047–1048` supplies 16.
`PartPlate.cpp:7684–7786` adds one fixed virtual item per applicable region
per bin, using zero-based bins `0–15`. The legacy `bed_exclude_area` uses
one bounding box per complete group of four points (`PartPlate.cpp:627–644`).
`src/libslic3r/Arrange.cpp:1311–1328` turns the caller's fixed polygons into
packer items and binds them to their own bins (`:1010–1017,1163–1173`). The GUI global job explicitly
passes 36 instead (`src/slic3r/GUI/Jobs/ArrangeJob.cpp:410–413`; `MAX_NUM_PLATES`
in `deps_src/libnest2d/include/libnest2d/common.hpp:14`).

In `crates/ares-core/src/plater/arrange_job.rs`, use 16 bins for the fixed
exclusion items only when `ArrangeScope::All` is requested by
`ArrangeOrigin::Cli`. The shared job currently uses 36 for both origins;
keep the geometry and per-bin replication in `plater/plate_list/arrange.rs`
unchanged. For example, the two legacy Kobra 3 regions produce 32 fixed
items rather than 72 in the CLI job.

Leave the GUI count, current-plate and per-plate counts (Native
`OrcaSlicer.cpp:5484,5516,5958–5959`), permitted plate count, and the separate
one-bin `arrange_cfg.excluded_regions` pass inflated by 1 mm (`:5991–5992`)
unchanged. Do not change placement dispatch, unarranged pose handling, or
physical print-volume admission. Single loaded-settings STLs routed through
`arrange_job/cli.rs::arrange_cli_stl` share the same CLI global rule; changing
which inputs reach that job is outside this slice.

## Public CLI comparison

Use the stock `Bambu Lab X1 Carbon 0.4 nozzle`, `0.20mm Standard @BBL X1C`,
and `Bambu PLA Basic @BBL X1C` presets. Slice seventeen separate
230 × 230 × 0.6 mm cuboid STLs with `--arrange 1 --slice 0`, without auto
rotation or calibration-region avoidance. The stock corner exclusion is
`[0,18] × [0,28]` mm. Native places the part assigned to bin 16, which has
no fixed exclusion copy, at the bed center `(128,128)`. The footprint overlaps
the corner. Native marks it outside, then drops the overlapping part from the
printable plate set and recycles plate 17 (`PartPlate.cpp:4516–4604,8374–8405`;
`OrcaSlicer.cpp:6089–6093`). It succeeds and emits G-code for plates 1–16 only.
Baseline Ares still has the fixed copy in that bin, places the part clear of
the corner and emits `plate_17.gcode` as well.

Run the public CLI against live official and seeded Native. Compare
successful exit/results and the set of nonempty `plate_<n>.gcode` outputs;
require that the overlapping plate-17 part has no printed plate in either
engine. With sixteen 230 mm parts, both must retain all 16 plates. With
seventeen 210 mm parts, both must retain all 17: the centered footprint
clears the corner. These controls distinguish an exclusion-region cutoff
from a plate-count limit. Do not assert internal blocker counts or freeze
Native G-code output.
