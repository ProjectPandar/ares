# Overhang perimeter reference speed

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) selects the overhang estimator's reference speed in `GCode::_extrude` (`src/libslic3r/GCode.cpp:9697-9699`). It selects `outer_wall_speed` when `is_external_perimeter(path.role())` is true. The predicate accepts only `erExternalPerimeter`, so `erOverhangPerimeter` uses `inner_wall_speed` (`src/libslic3r/ExtrusionEntity.hpp:62-77`).

Port that predicate at `crates/ares-core/src/project_slice/gcode_emit/motion/overhang.rs` in `reference_speed`. Share the existing `features::is_external_perimeter` predicate so role classification follows the same source rule. This slice covers the reference-speed selection in the estimator. Nominal path speed, volumetric and scarf caps, overhang band interpolation, cooling, and path segmentation are adjacent source boundaries outside the slice.

The flat-bed parity case uses a single wedge with a stock Prusa MINI 0.4 nozzle, the `0.20mm Standard @MINI` process, and its default PLA. It overrides only `overhang_4_4_speed` to `40%`. At Z0.4 the motion `G1 X90.281 Y86.655 E.01357` uses `F1200` in Native and `F960` at B76 `7123f9e65`, corresponding to 40% of 50 mm/s and 40 mm/s. The control sets the fourth band to an absolute 20 mm/s and uses the same geometry and motion feed as Native for that wall.

Compare the complete ordered G-code streams through the public project slicer and CLI with `golden::compare_ordered_bytes_generator_only`. The clean tests commit should fail the percentage case and pass the absolute control in each Native lane. After the fix, require both cases to pass and compare the broad overhang, speed, perimeter, and scarf parity inventories and outcomes against fresh runs on B76.
