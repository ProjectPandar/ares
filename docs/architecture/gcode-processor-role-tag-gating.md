# GCodeProcessor role-tag gating on `s_IsBBLPrinter`

- **Upstream source:**
  - `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:95-115,196,1321-1324,3898-3901,4429-4436` (`GCodeProcessor::Reserved_Tags`, `GCodeProcessor::Reserved_Tags_compatible`, `GCodeProcessor::s_IsBBLPrinter`, `GCodeProcessor::apply_config`, `GCodeProcessor::process_tags`)
  - `OrcaSlicer/src/libslic3r/GCode/WipeTower.cpp:755` (`WipeTower::finish_layer` emitting `GCodeProcessor::reserved_tag(ETags::Role)`)
- **Ares destination:**
  - `crates/ares-core/src/project_slice/gcode_emit/processor/estimate/session.rs`
  - `crates/ares-core/src/project_slice/gcode_emit/processor/estimate/fast_comment.rs`
  - `crates/ares-core/src/project_slice/gcode_emit/processor/estimate/seam.rs`
  - `crates/ares-core/src/project_slice/gcode_emit/processor/used_filaments.rs`

## Upstream behavior

In `GCodeProcessor.cpp:4429-4436`, extrusion role tags are matched strictly against the single active `reserved_tag(ETags::Role)` selected by `s_IsBBLPrinter` (`" FEATURE: "` when `s_IsBBLPrinter` is true, `"TYPE:"` otherwise):

```cpp
if (boost::starts_with(comment, reserved_tag(ETags::Role))) {
    set_extrusion_role(ExtrusionEntity::string_to_role(comment.substr(reserved_tag(ETags::Role).length())));
    if (m_extrusion_role == erExternalPerimeter)
        m_seams_detector.activate(true);
    m_processing_start_custom_gcode = (m_extrusion_role == erCustom && m_g1_line_id == 0);
    return;
}
```

`s_IsBBLPrinter` starts as `true` (`GCodeProcessor.cpp:196`) while `WipeTower.cpp:755` generates wipe-tower G-code (`; FEATURE: Prime tower`), and is then updated in `GCodeProcessor::apply_config` (`GCodeProcessor.cpp:3898-3901`) to `boost::starts_with(printer_model, "Bambu Lab")` before `GCodeProcessor::process_tags` runs. On non-BBL printers with a first-layer Type-1 prime tower (for example Qidi printers with `timelapse_type = 1`), `; FEATURE: Prime tower` does not match `"TYPE:"`, so `m_processing_start_custom_gcode` stays `true` across the first-layer prime tower until the first `;TYPE:` model tag, and that duration is included in `machine.prepare_time` (`; estimated first layer printing time`, `GCodeProcessor.cpp:1321-1324`).

## Ares discrepancy and fix

`MoveRecorder::tag_state` (`processor/moves/tags.rs:177-180`) already gates role tags on `tags.role` (`bbl_printer`) and `g1_line_id == 0`, whereas four sibling sites accepted both prefixes unconditionally:

1. `estimate/session.rs` and `estimate/fast_comment.rs` matched both `; FEATURE:` and `;TYPE:` without checking `bbl_printer`, clearing `prepare_stage` on `; FEATURE: Prime tower` on non-BBL printers and under-reporting `; estimated first layer printing time (normal mode)`.
2. `estimate/seam.rs` (`SeamDetector::role`) and `used_filaments.rs` (`UsedFilaments::comment_tags`) also accepted both `;TYPE:` and `; FEATURE: ` without checking `bbl_printer`.

Gate all four sites strictly on `bbl_printer` (`"; FEATURE: "` / `" FEATURE: "` vs `";TYPE:"` / `"TYPE:"`) and check `g1_line_id == 0` when entering `prepare_stage`, matching `GCodeProcessor.cpp:4429-4436`.

## Included and deferred behavior

- **Included:** `bbl_printer` gating for `ETags::Role` across `prepare_stage`, `SeamDetector::role`, and `UsedFilaments::comment_tags`.
- **Deferred:** Third-party producer comment dialects (`process_producers_tags`, `GCodeProcessor.cpp:4700-5165`), which do not fire on Ares-generated G-code.
