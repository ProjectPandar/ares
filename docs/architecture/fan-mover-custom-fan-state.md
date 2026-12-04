# FanMover custom-region fan state

## Upstream boundary

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` runs `FanMover::process_gcode` after CoolingBuffer in both layer pipelines (`src/libslic3r/GCode.cpp:5220–5249,5316–5342`). The same mover handles successive chunks. The owning rule is `FanMover::_process_gcode_line` in `src/libslic3r/GCode/FanMover.cpp`.

- A comment starting with `;_FAN_MOVER_SKIP_` assigns custom-region state from the `;_FAN_MOVER_SKIP_START` prefix and sets negative line time. Next, a comment longer than 16 bytes containing `; custom gcode` assigns custom-region state from the absence of `; custom gcode end`. The internal marker assignment and legacy comment assignment run in that order. The internal marker contributes neither a buffered record nor an ordinary flush. A legacy comment remains a normal zero-time record (`:445–469,523–524`).
- Every recognized part-cooling command clears pending kickstart. A command inside the custom region requests an immediate buffer flush while retaining the previous `m_back_buffer_fan_speed`. The normal flush handles emitted fan state through `m_front_buffer_fan_speed`, including duplicate suppression (`:333–341,435–440,469–497,524–541`). A chunk-end flush also tracks emitted fan state (`:42–63`).
- Outside the custom region, a fan increase is decided against the retained `m_back_buffer_fan_speed`. Lead-time relocation uses the existing role predicate. When applicable, its kickstart additionally compares against `m_front_buffer_fan_speed`. The immediate kickstart branch uses the existing change threshold. The ordinary command updates `m_back_buffer_fan_speed` after scheduling, including increases, decreases and unchanged values (`:341–436`).

For a 60% ordinary command, a 20% custom command, and a 40% ordinary command, the 20% command can set the emitted speed while the ordinary comparison still sees 60%. The 40% command goes through the ordinary buffer path as a decrease. With a legacy closing comment, this preserves the closing comment before the 40% command. With kickstart alone, it avoids inserting a full-speed pulse and delaying the 40% command.

## Rust destination

Apply the source rule in `crates/ares-core/src/project_slice/gcode_emit/fan_mover.rs`. `process_line` handles the two comment assignments and excludes the internal markers from buffering and flushing. `process_m_command` clears pending kickstart for a recognized fan command, requests the existing flush for a custom command, and updates `back_buffer_fan_speed` only after the ordinary branch. Reuse the existing `emit_front`, `flush_remaining` and `process_fan_command` for emitted speed, buffering and scheduling. The implementation uses the existing state fields and pipeline.

Deferred scope includes fan-command grammar and flavors, PWM and formatter behavior, motion and line-split arithmetic, ordinary flush thresholds, CoolingBuffer and toolchange wrapper generation, and the set of bytes passed to the layer pipeline.

## Public parity cases

Derive eight synthetic Ender-3 input archives from `tests/parity/fan-mixed-timing/control.3mf`. Keep geometry and all settings other than `layer_change_gcode`, `fan_speedup_time`, and `fan_kickstart`. Run each case independently through live Native, the public Ares slicing API, and the Ares CLI. Compare the complete ordered streams with the harness’s generator-banner normalization.

| Input | Timing | Layer macro | Expected before the port |
|---|---|---|---|
| `lead-legacy` | 0.3 s lead | Legacy custom comments around the part-fan command | Difference at custom-end ordering |
| `kick-legacy` | 0.3 s kickstart | Legacy custom comments around the part-fan command | Extra full-speed pulse and delayed target |
| `kick-internal` | 0.3 s kickstart | Internal skip markers around the part-fan command | Extra full-speed pulse and delayed target |
| `off-legacy` | Off | Legacy custom comments around the part-fan command | Exact |
| `kick-plain` | 0.3 s kickstart | Ordinary comments around the part-fan command | Exact |
| `kick-aux` | 0.3 s kickstart | Legacy custom comments around the auxiliary fan command | Exact |
| `kick-empty` | 0.3 s kickstart | Empty | Exact |
| `lead-empty` | 0.3 s lead | Empty | Exact |

Run the committed tests with both Native reference lanes before changing production code. Require all eight to match in both lanes after the port.
