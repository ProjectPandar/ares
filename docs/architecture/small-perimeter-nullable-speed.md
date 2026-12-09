# Nullable small-perimeter speed

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
declares `small_perimeter_speed` as a nullable float-or-percent vector in
`src/libslic3r/PrintConfig.cpp:2712–2723`. The Advanced Speed tab exposes the
speed and threshold (`src/slic3r/GUI/Tab.cpp:3240–3241`). For this key, the
`nil` witness was produced by hand-editing `Metadata/project_settings.config`
in a saved 3MF. An ordinary GUI save that writes `nil` for this key has not
been established.

`src/libslic3r/GCode.cpp:8586–8593` resolves the speed for qualifying loops.
An explicit zero uses half the outer-wall speed. A concrete nonzero setting
uses its absolute speed or its percentage of the outer-wall speed. The
per-path selector applies the result only when it is positive and the role
is a non-bridge perimeter (`GCode.cpp:8672–8676`). The positive comparison
with the nullable NaN sentinel is defined and leaves the regular path speed
in place.

In Ares, `crates/ares-core/src/project_slice/gcode_emit/motion/options/build/region.rs`
currently resolves any nonpositive result to half the outer-wall speed. Replace
that fallback with explicit nullable slot selection in the region option
projection. Carry presence into the loop selector in
`crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths/small_perimeter.rs`,
where a missing override selects the regular path speed and an explicit zero
selects the half-speed rule. Honor the existing vector lookup order (indexed
slot, then first element) and the existing loop-length and role predicates.
Support, overhang and acceleration consumers are deferred.

Use synthetic saved projects with a qualifying closed loop. Compare complete
normalized G-code with Native in both reference modes for nil, explicit zero
and a concrete setting. Verify that the Native loop uses regular wall speed for
nil, half outer-wall speed for zero and the configured speed for the concrete
control.
