# Infill rotation template compares absolute Z

`calculate_infill_rotation_angle` (`OrcaSlicer/src/libslic3r/Fill/Fill.cpp:84-133`)
keeps `limit_fill_z` in build-plate coordinates (initialized from the first
object layer's `bottom_z()`) while `Layer::slice_z` is measured from the top of
the raft (`PrintObjectSlice.cpp:82-105`). Its window test therefore compares
`limit_fill_z < layer.slice_z + print_z_offset`, where
`print_z_offset = object->slicing_parameters().object_print_z_min`
(`Fill.cpp:111-114,125`). With a raft (`object_print_z_min > 0`) omitting that
offset skips the first template window, rotates sparse infill differently from
layer 2.5 onward, and changes the layer time the cooling slowdown sees
(`F836` vs `F953` on `simple-rotation-list/meta-space-control.3mf` with three
raft layers and supports).

Ares `project_slice/group_fills/params/projection/rotation/meta.rs` has the
same meta interpreter but its `MetaLayerContext` lacks the offset and line 205
compares `limit_fill_z < layer.slice_z`. It must carry the object's
`object_print_z_min` (equal to the first planned layer's `bottom_z`) and add it
to `layer.slice_z` in that test. The change only affects meta rotation
templates on objects with a raft; non-raft and non-meta templates are
unchanged.
