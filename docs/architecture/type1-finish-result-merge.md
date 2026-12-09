# Type1 finish-result merge

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode/WipeTower.cpp:5118–5128`, keeps a standalone finish
result when the layer has no toolchange results. When toolchange results
already exist, it merges the finish result only if `is_valid_gcode`
accepts it. That predicate examines newline-terminated lines, strips
spaces, and looks for a nonempty line that does not start with `;`
(`:142–169`). A finish result containing only tower tags does not qualify.

Use that predicate at the existing merge in
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/generate.rs`.
Preserve the choice of merge position for results with commands, including
non-extruding commands. Preserve the separate smooth-timelapse wall, the
standalone finish result, and the finish-block depth and filament checks.
Do not change how the integration emits a prepared result or prepares a
wipe from its end position.

## Public behavior

On a synthetic X1 Carbon 0.4 mm two-category tower, switching only
`timelapse_type` from traditional to smooth can produce a finish result
with no commands. The existing toolchange must then retain its own
endpoint and departure wipe, without a connector to the empty finish
result. Traditional timelapse and a smooth layer that still generates
real finish commands must retain those commands. Compare complete ordered
Native, public API, and CLI G-code with only generator-banner normalization.
