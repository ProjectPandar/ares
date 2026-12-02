# Sequential printing on a belt

## OrcaSlicer boundary

At OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/PrintApply.cpp:1956–1959` separates belt instances into
individual `PrintObject`s because their bed positions affect their layer Z.
`src/libslic3r/Print.cpp:2238–2254` applies sequential clearance validation.
`src/libslic3r/GCode.cpp:3500–3529,3614–3652` counts printable layers and selects
instance and tool order. The sequential loop at `GCode.cpp:4640–4737` sets the
next origin, retracts, travels at the clearance height, travels to the next
origin, and emits the next instance. `GCode.cpp:4704–4737` resets the belt band
and temperature phase, but `GCode.cpp:6648,6684–6689` measures printable layer
height from the preceding layer unless this is a physical first layer.

`src/libslic3r/BeltGCode.cpp:13–18,34–47` installs belt kinematics and projects
instance origins. `src/libslic3r/GCode/BeltKinematics.cpp:16–26` maps logical
positions to the machine frame. The clearance lift is not forced: redundant
moves are omitted by `src/libslic3r/GCodeWriter.cpp:1156–1195,1279–1293`.
Both actual Z moves and the XYZ travel, including any deferred lift, use the
writer mapping (`GCodeWriter.cpp:1001–1009,1063–1129`).

For the highest-bed-temperature formula, the first-layer filament set comes
from each object's physical first tool layer (`Print.cpp:3668–3696`,
`src/libslic3r/GCode/ToolOrdering.cpp:506–533`), not the first emitted path.
The temperature phase waits until the belt band is past (`GCode.cpp:6873–6882`)
and uses that physical set (`GCode.cpp:5532–5542,6958–6964`).

## Ares destination

Keep `project_slice/gcode_emit/layers/drive.inc` and `layers/transition.rs`
as the common sequential emitter. At the belt boundary use the projected
origin and existing belt writer to format actual clearance, deferred lift,
and destination moves without conflating logical and machine positions.
Preserve the preceding printable Z across belt phases for `;HEIGHT`, without
changing extrusion heights or Cartesian output. The existing processor
continues to estimate all moves and emit `M73` from elapsed and total time
(`src/libslic3r/GCode/GCodeProcessor.cpp:730–751,1444–1472`).

Use the physical first-layer tools for highest-temperature selection in
belt sequential printing; do not suppress temperature commands or infer
the writer cache from machine-start text. Keep by-layer selection unchanged.

Extend `project_slice/belt.rs::admit` to ordinary sequential placements
with one shared tool and no active purge or wipe-tower behavior, only once
both standard and stock profiles match. Preserve clearance validation,
volume and material restrictions, and the multiple purge marker diagnostic.
Sequential purge, wipe towers and priming tool changes are outside this
slice. A plate with no printable placements reaches the existing
`project_slice/state.rs` empty-plate path (`src/OrcaSlicer.cpp:6564–6573,7047–7055`):
return `-50` (shell status `206`) and produce no G-code.

## Verification

Use synthetic same-model copies and distinct-model placements for standard
and stock IdeaFormer IR3 V2 settings. Compare the complete Native, API,
and CLI G-code in both reference modes with the existing generator
normalization and no config mask. Include clearance lift with and without
Z hop, empty-plate behavior, and a rejected sequential configuration
outside this slice. Run the Cartesian sequential and belt by-layer
regressions in both modes; preserve existing selected names and outcomes.
