# BBL initial extruder re-selection before the first layer

On BBL printers the start sequence selects two different
filaments in order. `GCode::_do_export` first puts the writer on
the first non-support filament
(`m_writer.init_extruder(initial_non_support_extruder_id)`,
`GCode.cpp:4418`) so its filament-start G-code renders in the
machine-start block (`:4431`), then — after the preamble — puts
the writer on the initial filament (`:4516-4520`):

```cpp
if (wipe_tower_type != WipeTowerType::Type2
    || !(has_wipe_tower && print.config().single_extruder_multi_material_priming))
{
    file.write(this->set_extruder(initial_extruder_id, 0.));
}
```

`set_extruder` returns empty output when the writer already sits
on that filament (`GCodeWriter::need_toolchange`,
`GCodeWriter.cpp:1678`: no current filament, or a different one),
so the re-selection is a no-op whenever the initial filament is
also the first non-support filament. When they differ — the
initial filament is a support filament — the full change block
(retract, filament end/start templates, filament-change G-code,
temperatures) is emitted there, before the spaghetti-detector
open (`M981 S1`, `GCode.cpp:4632-4635`) and before the first
layer. `process_layer_change_gcode` then reads the writer's
actual filament for its `current_filament_id` overlay
(`GCode.cpp:6114`).

Ares ports the first half only: `append_print_preamble`
(`layer_gcode/startup.rs:20,46`) selects the non-support
filament for the BBL filament-start render, and the BBL branch
(`:178-188`) goes straight from the temperature wait and
exhaust/preamble to the `M981` line. The writer therefore stays
on the non-support filament into the first layer: the initial
filament's change block is emitted later (at its first tool
bucket, after the first layer-change render and after `M981`),
and the first `layer_change_gcode` render reports the
non-support filament as current.

Fix: in the BBL branch of `append_print_preamble`, between the
exhaust/preamble append and the `M981` line, run the existing
initial `set_extruder` port (`tool_transition::initial`, the
same seam the non-BBL startup path uses) for the initial
filament at z = 0, under the upstream gate above and the
`need_toolchange` no-op. The gate's operands map to existing
Ares state: a Type2 tower is a present wipe-tower integration
whose data is not Type1 (`wipe_tower::Integration`), tower
presence is the integration being present, and priming is
`single_extruder_multi_material_priming`.

The same seeded-parser semantics covers the change render
inside that re-selection: `init_extruder` (`:4418`) moves only
the writer, so the persistent `current_extruder` still holds
the seeded initial filament (`:3760`) until the first
`set_extruder` publishes the new tool at its end (`:11408`);
a `change_filament_gcode` template therefore reads the seeded
initial filament as `current_extruder` while `next_extruder`
is the incoming one. Ares tracks BBL init with a one-shot
emission-state flag, set when the BBL preamble selects the
non-support filament and cleared when the first `set_extruder`
completes; while set, the change-render config keeps
`current_extruder` at the initial filament (the same override
the not-yet-selected non-BBL path already applies). This slice is a
rewrite of `GCode.cpp:4516-4520` into that existing destination
boundary; included behaviour is exactly the gated
re-selection and its placement before `M981`. The non-support
selection, the `;VT<initial>` line, and the non-BBL branch are
unchanged. Deferred: a wipe-tower dispatch mismatch on
support-first Type2 projects (separate slice), and the PA-test
and by-object orderings (`GCode.cpp:4610-4629`, `:4640` region),
which this slice does not re-witness.

Witnesses, whole-G-code comparison through the live CLI/API
seam in both Native lanes, on the tracked X2D fixture
(`tests/parity/filament-group-flush-mechanisms/x2d_pla_auto_map_first_filament_head1_only.3mf`),
whose saved settings are Type2 tower with
`single_extruder_multi_material_priming=0`:

- Support-first variant (`filament_is_support=["1","0","0"]`)
  with a `layer_change_gcode` marker reading
  `current_filament_id`, `current_extruder_id`,
  `initial_extruder`, `initial_no_support_extruder` and
  `plate_number`: the first render reads `cf=0` (the initial,
  support filament), and the initial filament's change block
  sits before the `M981` detector open.
- Stock control (no support filament, same marker): initial
  and non-support filaments coincide, the re-selection is a
  no-op, and the output is byte-equal.
