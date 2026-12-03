# Planar brims on plates with rafts

In OrcaSlicer 2.5.0, [`PrintObject::has_brim()`](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Print.hpp#L419-L423) excludes objects with a raft. A positive resolved `raft_layers` makes [`has_raft()`](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Print.hpp#L507-L510) true even when ordinary support is disabled. [`Print::has_brim()`](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Print.cpp#L852-L855) is true when at least one print object has a brim. [`Print::process`](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Print.cpp#L3855-L3871) calls the planar brim generator only when that print-wide predicate is true.

Apply the raft term to the existing brim participation rules over resolved print objects before `BrimPlan::generate_all` prepares planar brim geometry in `crates/ares-core/src/project_slice/gcode_emit/brim.rs`. Return no planar plans when no object qualifies. Keep the print-wide decision separate from per-owner geometry: `make_brim` still receives the full object/extruder ordering when called. Do not drop a raft object's occupied areas from clipping or grouping solely because that object cannot activate planar brim generation.

Native also distinguishes a physical first layer from an object's first model layer. [`GCode::process_layer`](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/GCode.cpp#L6645-L6649) checks layer ID zero and bottom Z at the bed, and [`generate_object_brim`](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/GCode.cpp#L6019-L6060) returns early for planar brim when that check is false. In the existing `gcode_emit/layers` emission path, a first model-layer visit above a raft must not act as a first-layer opportunity to emit a planar brim. On a plate with two disjoint objects that both request outer brim, one with a raft and one without, the raft-free object keeps its bed-level brim and the raft object does not get an additional brim above its raft.

This slice does not change brim type or width participation apart from the raft term, raft/support generation, belt brims, or brim geometry, ownership, and ordering on raft-free plates.

Verify through the public slicing API and CLI using stock Ender-3 fixtures:

- A 10 mm cube with outer brim and three raft layers emits no planar brim.
- Changing only that cube's brim type to no brim preserves parity with the raft still present.
- Changing only the original cube's raft layer count to zero preserves parity with the outer brim present.
- Two disjoint outer-brim prisms, one with a three-layer object override and one without a raft, retain only the bed-level brim in the ordered G-code.

Compare the entire ordered G-code to live OrcaSlicer output in Official and Seeded with only the existing generator-line normalization.
