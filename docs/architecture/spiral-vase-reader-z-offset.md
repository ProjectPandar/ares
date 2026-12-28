# SpiralVase reader start Z

`SpiralVase::SpiralVase` (`OrcaSlicer/src/libslic3r/GCode/SpiralVase.hpp:24-30`)
initializes its `GCodeReader` with `m_reader.z() = (float)m_config.z_offset`.
`SpiralVase::process_layer` (`SpiralVase.cpp:91-116`) computes `layer_height`
as the sum of Z-only G1 deltas against that reader and then sets the ramp base
to `z - layer_height`; the emitted initial Z line and every ramp point
(`SpiralVase.cpp:145-150,171-172`) therefore start from `z_offset` when the
first layer begins above it.

Ares carries this reader state in
`gcode_spiral_vase::ProjectSpiralVaseRunState::new`
(`crates/ares-core/src/gcode_spiral_vase/project.rs`) and builds its
configuration in
`project_slice::gcode_emit::spiral_vase::SpiralVaseFilter::from_traversal`
(`crates/ares-core/src/project_slice/gcode_emit/spiral_vase.rs`). The pass
must seed the reader's Z with the float-converted printer `z_offset` before the
first layer is processed. The start Z and first-layer ramp are then identical
to the original; later layers and non-spiral slicing are unchanged.
