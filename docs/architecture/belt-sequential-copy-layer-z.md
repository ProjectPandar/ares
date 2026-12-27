# Belt sequential copies keep their own layer print_z

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `libslic3r/GCode.cpp:4639-4744` chooses the layer schedule by print
  sequence. With `PrintSequence::ByObject` and no wipe tower, the
  `print_object_instances_ordering` loop calls
  `collect_layers_to_print(object, belt_printer)` for each print object at
  `:4715`; the per-object list keeps that object's `print_z` values.
- `libslic3r/GCode.cpp:2492-2545` (`collect_layers_to_print(const Print&)`)
  is the by-layer path. Only there do layers from different print objects
  with nearly equal `print_z` merge, and `:2540` assigns the average
  `0.5 * (first + last)` to the merged chunk.
- `libslic3r/GCode.cpp:6610-6690` (`process_layer`) formats `print_z` with
  `%g`, computes `height = float(print_z) - m_last_layer_z`, and keeps
  `m_last_layer_z = float(print_z)`. A print object whose layer Z is
  shifted by a few micro-millimetres can therefore sit on the opposite
  side of an f32 rounding boundary from another copy's Z.

## Ares boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs`
  (`build`, the Z-grouping loop before `Schedule` construction)
- `crates/ares-core/src/project_slice/gcode_emit/layers.rs` (`DrivePhase`,
  by-object phase selection)

## Included behaviour

- On belt printers, sequential copies of one model are split into separate
  print objects with slightly different `BeltSlice::print_z_offset` values
  (the belt tilt turns small placement differences into Z differences).
- With `print_sequence == "by object"` and no wipe tower, Z grouping must
  stay within one `LayerToPrint::object_index`; copies must not be merged
  and averaged with a neighbouring print object.
- By-layer grouping still merges near-equal Z entries across objects and
  keeps the average Z, matching `GCode.cpp:2540`.

## Deferred

- No change to `BeltSlice::print_z_offset` computation, f32 HEIGHT
  formatting, or the per-instance origin projection.

## Failure modes

- Merging a by-object copy's layer Z with another copy's Z shifts
  `layer_z` by half their micro-millimetre difference. This flips f32
  `;HEIGHT:` values between `0.200012` and `0.199951` and moves machine
  coordinates that land on a 0.001 mm rounding boundary (for example
  `Y1.462` vs `Y1.463`).
- The same averaging also corrupts the negative HEIGHT when a sequential
  copy starts at a lower Z than the previous copy's last layer
  (`-8.20001` vs `-8.2`).
