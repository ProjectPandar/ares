# Slicedata cache records pre-export fill flow

`--export-slicedata` serializes `ExtrusionPath::mm3_per_mm` from the fill
layer paths before `GCode.cpp:9481-9485` applies
`bottom_solid_infill_flow_ratio` and `internal_bridge_flow`. Ares pre-bakes
those ratios into `FillExtrusionPath::mm3_per_mm` so the G-code emitter sees
the final cross-section, but the cache conversion must undo that pre-bake.

`project_slice/slicedata/capture/convert.rs::fill_path` now recomputes the
pre-export ordinary rectangular cross-section from the stored path width and
height for `BottomSurface` and `InternalBridgeInfill`, matching Native's
`Print.cpp:6072` cache values while leaving the emitted G-code unchanged.
