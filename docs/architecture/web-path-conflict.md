# Browser FFF path-conflict warnings

## Upstream boundary

OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/libslic3r/Print.cpp:3946–3966`: `Print::process` checks the completed extrusion paths of distinct objects or instances, with a fake wipe tower only when present. With checking enabled, it stores the optional conflict and continues processing. `src/libslic3r/GCode/ConflictChecker.cpp:238–246,289–323` allows conflicts without a tower and returns the object names and the bottom Z of the conflicting bucket. Fewer than two instances without a tower cannot conflict.
- `src/libslic3r/Print.cpp:4000–4027`: `Print::export_gcode` runs the normal exporter, then copies the optional conflict to `GCodeProcessorResult`. The conflict is result metadata, not an exporter input, a `PrintStateBase::Warning`, or a slicing failure.
- `src/slic3r/GUI/BackgroundSlicingProcess.cpp:253–323` calls both operations and finishes without promoting a conflict to an error. `src/slic3r/GUI/PartPlate.hpp:668–683` excludes the conflict from the checks that restrict printing or export. These consumers explain why the browser keeps its successful result. `src/OrcaSlicer.cpp:7134–7138` is a separate, CLI-only refusal policy.

## Browser behavior

For a browser FFF processed slice with no scheduled wipe tower, use the existing path-conflict checker after path preparation. On a hit, retain the two names in the order returned by the checker and the conflicting bucket's bottom Z in millimeters. Keep both names even when identical. Bottom Z is not the layer number or the top of the extruded layer. A conflict does not change the G-code, reject the slice, or disable download. Ordinary processing, cancellation, and I/O errors retain their existing behavior.

Show a non-blocking serious warning on the completed plate with the native text (`Serious warning:\nConflicts of G-code paths have been found at layer <layer>, Z = <height:.2f>mm. Please separate the conflicted objects farther (<name1> <-> <name2>).`), a `Jump to [<second name>]` link that selects the second conflict instance on Prepare, and a close button. The result also carries the viewer layer index at bottom Z and both object/instance identities so the browser does not infer them. Store the conflict with that plate's completed slice, not as a global warning or progress event. Replacing, invalidating, or changing the selected completed result follows the existing slice state, so a conflict-free result does not retain an earlier notice. Local G-code export still downloads the completed result's bytes without adding an acknowledgement step.

## Ares boundaries

| Destination | Responsibility |
| --- | --- |
| `ares-core`: `project_slice/gcode_emit/conflict.rs` and `orchestration.rs` | Reuse the existing checker and schedule at the `Print::process` boundary. The current name-only check and its CLI activation flag are not the browser result contract. On the browser route, enable checking without a scheduled tower without opting into CLI refusal. Retain the conflicting bucket's bottom Z with the pair rather than deriving it from emitted moves. Preserve checked CLI, `--no-check`, and existing tower-enabled behavior. |
| `ares-core`: `gcode_processor.rs::GCodeProcessorResult`, carried by `ProcessedGCode` | Carry the optional conflict as result data separate from `PrintWarning`. It becomes available on successful processing/export; no change to emitted bytes or to the G-code parser. |
| `ares-wasm`: browser processed slice entry points in `plater.rs` and the browser profile slice consumer in `profiles.rs`; `moves/processed.rs::SliceOutput::from_processed` | Select the browser behavior for processed plate slicing, including with selected presets. Pass the structured conflict through `SliceOutput` beside the existing G-code and preview data. Do not activate it through a byte-only or CLI entry point. |
| `web/packages/ares-wasm-js/src/workerViewer.ts::processedResult` and `toolpaths.ts::SliceResult` | Expose the name pair and numeric bottom Z as optional result data, not as a decoded log message or toolpath vertex field. |
| `web/app/src/state/actions.ts`, the completed plate slice state, and the web UI | Publish the notice from the currently selected result. Keep the existing success state, preview, and G-code export. Do not detect conflicts in the UI or infer them from bounding boxes. |

## Native comparison and browser checks

- Reuse `tests/parity/planar-cut/cut-prism.3mf`: horizontal cut at Z=5 mm, keep both halves and leave their overlapping plate positions unchanged. The two halves both start at Z=0 mm and have heights of 7 mm and 5 mm. Use the same prepared scene and effective configuration for both slicers; the affected plate has no active wipe tower. For the control, retain both halves but separate them on the same plate with both in bounds, changing only placement. Verify that Native reports no conflict for this control.
- Extend the existing pinned cut-plane engine probe. Run actual `Print::process` and `Print::export_gcode`, supplying a `GCodeProcessorResult` to export. Use `printf` to capture `has_wipe_tower`, presence or absence of the exported conflict, the two names, and bottom Z at sufficient precision to recover the Native float. Record successful export and a nonempty G-code file. Do not use the CLI status, a log-string parser, or a GUI driver as the oracle. Run Native with a single TBB lane and verify repeatability: `ConflictChecker.cpp:289–305` publishes the first entry accumulated by parallel ranges, not a concurrency-independent earliest-hit contract.
- Compare the public browser processed result to that receipt: both names in order and bottom Z in the reported units for the hit, and no conflict for the separated control. Exercise the app's completed-slice notice and G-code download on the hit; verify the notice displays the returned pair and height, with download still usable and carrying the completed G-code. The control also succeeds and produces G-code with no notice. Assert no exact Orca GUI wording or UI behavior beyond the observable notice and successful export.

## Deferred

- Tower-enabled browser conflicts, including the existing fatal branch, require a separate witnessed scene. CLI refusal policy, regular print-step warnings, parsing previously exported G-code, GUI notification and selection behavior, and parallel conflict-winner ordering are outside this slice.
- Whole-file G-code parity for this scene is separate from carrying conflict data. The headless Native engine sample produced 207,969 bytes and the Ares browser download 211,805 bytes. After existing generator normalization, the first differing line is line 10: Native `; external perimeters extrusion width = 0.42mm`, Ares `; THUMBNAIL_BLOCK_START`. The engine sample does not run the GUI thumbnail callback. Do not change or mask G-code output to close this difference here.
