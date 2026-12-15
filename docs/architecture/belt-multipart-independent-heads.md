# Two independent belt heads on one multipart object

## OrcaSlicer behavior

Paths refer to `src/libslic3r` in OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

`PrintApply.cpp:1956–1959,1156–1170` creates a print object per belt placement and assigns a region to each model part. A part inherits its object's extruder unless it selects another (`Model.cpp:2689–2700`, `PrintObject.cpp:4378–4419`). `Print.cpp:689–714` collects demand from both regions and model selectors. `GCode/ToolOrdering.cpp:825–894,2903–2908` collects the tools that actually print on each layer.

For non-BBL automatic mapping, `ToolOrdering::get_recommended_filament_maps` assigns each of the two filaments to the corresponding head before grouping (`GCode/ToolOrdering.cpp:1759–1767,1796–1812,1901–1916`). Each head has one nozzle. `MultiNozzleUtils.cpp:319–350` exposes one-based head IDs and zero-based nozzle groups. `GCode/ToolOrdering.cpp:3063–3092` merges only used slots into the saved head and volume maps and writes the complete nozzle map. If only the first slot prints, the saved `1,1` head map survives alongside nozzle map `0,1`.

`GCodeWriter.cpp:262–278,803–830` selects the physical head and emits the filament's tool command. A switch can retract and wipe along the previous path (`GCode.cpp:10838–10862,11058–11065`). Belts exclude the classic tower and use a purge prism only when enabled and marked (`Print.cpp:5189–5196`, `BeltPurge.cpp:47–61`). `GCode.cpp:2183,11644–11654` subtracts the mapped head offset before the belt transform and axis remap (`GCode/BeltKinematics.cpp:17–22`, `GCode/MachineKinematics.cpp:7–17`). Reversing X makes a positive X offset increase machine X.

## Admission in Rust

Extend the temporary restrictions in `crates/ares-core/src/project_slice/belt/volume_admission.rs` and `filament_admission.rs` for one by-layer X-belt placement with exactly two nonempty ordinary parts. Both may use one slot or select different slots in either order. Keep the [independent-head hardware and material requirements](belt-independent-heads.md), including complete head columns, two plain slots and Auto For Flush. Keep the existing separate-object assignment rule and the single-nozzle paths intact.

Reuse `project/effective_config/usage.rs` for selectors, `options/project_variants/filament_maps.rs` for static maps, and `project_slice/gcode_emit` for tool order, retraction and offset changes. Defer additional placements, by-object ordering, feature-specific selectors, other part overrides, ranges, paint, helpers, cutters, supports, rafts, brims, purge prisms, custom tool events, mixed materials, other mapping modes and nozzle clusters for this layout.

## Verification

Compare Native-saved synthetic projects with live Native through the public CLI and slicing API. Exercise both part assignments, each head alone and a zero-offset control. Check tool order, per-slot use, maps, wipe paths and the second head's X displacement. Compare complete ordered G-code with only the generator line normalized, and CLI reports with only elapsed times normalized. Keep the separate-object, single-nozzle and malformed-head cases alongside these comparisons.
