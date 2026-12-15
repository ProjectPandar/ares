# Reject partially outside instances before applying a plate

## Order in OrcaSlicer

At `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `libslic3r/Model.cpp:839–847,2548–2559,3973–4031` updates each instance's print volume state and counts fully inside instances. A part that crosses the boundary, or an instance with both inside and outside model parts, sets both flags. Volumes below the bed contribute neither flag.

`OrcaSlicer.cpp:6442–6445,6522–6527,6558–6673` checks each requested plate. An inside count of zero stops the job with `CLI_NO_SUITABLE_OBJECTS` (−50). Otherwise the CLI walks objects and instances in model order. A skipped loaded ID bypasses the following checks. A partially outside instance stops slicing immediately with `CLI_OBJECTS_PARTLY_INSIDE` (−52), even if marked nonprintable. An inside instance contributes triangles to the running limit. A fully outside instance contributes nothing. Thus an earlier triangle overflow takes precedence over a later boundary crossing, and reversing the objects can change the error.

On a multi-plate request the first pass checks all plates before exporting G-code (`OrcaSlicer.cpp:7054–7055,7289–7293`). A failure on a later plate retains settings from the preceding plate (`:6924–6932`). Selecting only that later plate starts with zero report settings. The CLI records the failing plate and reason (`:220,222,535–579`), logging the object name for −52 and the pre-apply empty-volume message for −50 (`:6563,6617`).

## Rust boundary

`ares-core` uses the existing instance classifications in `project_slice/state/print_volume.rs`. `project_slice/state.rs` checks admission after counting and handling fresh skipped IDs, before manual filament checks and print creation. This prevents `project/effective_config/grouping.rs` from silently discarding a partially outside instance when another instance fits. The project slicing API returns the heated-bed boundary error. `ares-cli` translates it into the exit status and report and sends both pre-apply diagnostics through the configured log sink. The existing empty-volume reasons and stderr rules stay in effect.

An explicit selection with no matching model objects fails during import (`libslic3r/Format/bbs_3mf.cpp:2202–2223`, `libslic3r/Model.cpp:500–501`). A plate with no instances in a globally loaded model reaches the same pre-apply count as an off-bed plate. `project/domain/plate_selection.rs` preserves this distinction. `apply_plate` returns `EmptyVolumeBeforeApply` for a zero count without the rotation hint and `PartlyOutside` for a crossing. Callers receive these errors unchanged regardless of whether they request a report. The later empty-print check (`OrcaSlicer.cpp:7048–7055`) retains its own failure and does not trigger the pre-apply log.

Placement, bed geometry, the rotation hint for multiple inputs, diagnostics after skipping every object, and empty prints after application are outside this change.

## Verification

Compare raw STL combinations and projects saved by the reference slicer. Exercise both instance orders, triangle limits, fully outside and empty plates, nonprintable items, all plates and explicit selections. Check CLI status, stderr, log destination and contents, report fields, and the presence of G-code. Compare public API outcomes on the same saved bytes. Include successful controls for the selected first plate and for objects entirely beyond a plate that also contains a valid model.
