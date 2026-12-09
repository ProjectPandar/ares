# P1: Final G-code plugin hook

This slice completes `GCodePostProcess` in the [P1 core seam](plugin-p1-core-seam.md)
under [ARD-0112](ard-0112-plugin-host.md). Do it before scoped option overrides
or the Wasmtime host: the core interface already resolves capability
selection and names the final step, but cannot run it. The whole-file hook
finishes the upstream dispatch seam and gives a future host an observable
end-to-end witness without requiring geometry edits or guest option encoding.

## Source and destination

Upstream paths are relative to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

| Upstream | Included behavior and Rust destination |
| --- | --- |
| `src/libslic3r/Print.hpp:132–138`, `SlicingPipelineStepPlugin` | Fire `psGCodePostProcess` outside `Print::process()`. Reuse `GCodePostProcess` in `crates/ares-core/src/plugin.rs`. |
| `src/slic3r/GUI/PostProcessor.cpp:266–331,502–510`, `run_post_process_plugins` and `run_post_process_scripts_impl`; `src/slic3r/plugin/PluginManager.hpp:477–521`, `execute_capabilities_from_refs` | Call the selected capabilities serially in selection order, after completed export, mutating the same working output and abandoning it on failure. Reuse `PluginSliceSession` selection and error handling in `plugin.rs`; add the final-byte step to `project_slice/gcode_emit/orchestration_finish.rs`. An Ares byte buffer replaces the GUI working file. |
| `src/slic3r/plugin/pluginTypes/slicingPipeline/SlicingPipelinePluginCapability.hpp:17–32`, `SlicingPipelineContext` | This is a print-wide callback with no live object or print graph. Expose only the borrowed complete export bytes through `HookInput`. A replacement owns its bytes through `HookEdit`. |
| `src/libslic3r/GCode.cpp:3032–3059,3075–3078`, `GCode::do_export`; `src/slic3r/GUI/BackgroundSlicingProcess.cpp:288–302,861–871`; `src/libslic3r/Print.cpp:5777–5800`, `Print::reload_gcode_moves`; `src/libslic3r/GCode/GCodeProcessor.cpp:3917–3933`, `GCodeProcessor::process_file` | Take the output after export finalization. Use the existing Ares processor in `project_slice/gcode_emit/processor.rs` to analyze final edited text without post-processing it again. Unlike OrcaSlicer's non-BBL viewer, Ares always aligns its processed viewer output with the returned bytes. Unlike OrcaSlicer's BBL reload, it also updates the estimates it returns. |

No Python, script execution, file or target names, upload targets, or arbitrary
config access is added. The export's config comments are already part of the
bytes a final hook sees. This slice does not add typed options, Wasmtime, JS,
checkpoint reuse, or any new slicing stage. The existing emitter and processor
remain the implementations of the upstream export and analysis boundaries.

## Bytes and publication

- Add `HookInput::GCodePostProcess(&[u8])` and `HookEdit::ReplaceGCode(Vec<u8>)`.
  Only selected capabilities that declare `GCodePostProcess` participate, once
  per exported plate. Each sees the latest accepted bytes in the current export.
  `Unchanged` keeps those bytes. Reject a wrong edit variant or invalid UTF-8 as
  `PluginError::InvalidEdit` tagged with the capability and step in `SliceError`.
  Core does not validate edited commands for printability or safety.
- Stage only the active final hook path. Run the existing export into that buffer
  through all of `process_to_sink`, including progress, metadata substitution,
  and optional preheating injection. This is after the emitter's ordinary
  printable-area and template checks, not another pass through those checks.
  If every capability returns `Unchanged`, publish the staged bytes with the
  ordinary processor result; do not analyze them again.
- Publish the last accepted bytes exactly, including plugin line endings and
  presence or absence of a final newline. Both buffered exports and sink
  exports use this boundary. `StreamedGCode::bytes_written` counts final bytes.
  Check cancellation during dispatch and before publication. An execution error,
  invalid edit, or cancellation before publication leaves the caller's sink
  untouched, even when an earlier capability made a valid edit. Ordinary sink
  write and flush errors still propagate; a sink is not a transactional store.
- Reject a selected final hook on sliced-3MF routes with
  `SliceError::UnsupportedProjectFeature` before finalization and without calling
  that hook. Both saved-project and direct-STL archive capture use the same
  export spine (`project_slice/gcode_emit/orchestration.rs`); archive metadata
  is built from the original slice and is not reconciled with arbitrary edits.
  An unattached or geometry-only selection does not change archive behavior.

## Viewer and metadata policy

After an accepted replacement, analyze the published text with the slice's
resolved machine and filament context, including nozzle mapping when relevant.
Do not route the text through the export writer with progress disabled: that
path still substitutes material and time comments and can change line endings
(`project_slice/gcode_emit/processor/export_stream.rs:45–111`). Use analysis
only, with no progress injection, comment replacement, cooling/preheating pass,
or re-emission. Rate and material figures are estimates for commands supported
by the existing processor, not printer guarantees.

| Data | After replacement |
| --- | --- |
| Viewer moves and line references | In move-recording calls, rebuild moves, layer grouping, parsed custom events, and the existing one-based `MoveVertex::gcode_id` references against the edited text. Do not reuse the pre-edit line map. There is no public byte-offset table to replace. Non-recording calls still do not collect a viewer move list. |
| Structured processor estimates and print totals | Recompute time, per-move estimates where requested, filament use and derived totals from the edited text and resolved slot settings. Do not retain estimates from the original export. Omit per-object mass attribution after replacement: its geometric locator describes the original toolpath, not arbitrary edits. Slice warnings still describe the source print and its original planning. |
| Embedded `M73`, time-estimate header, layer and filament totals | Pass through exactly what the plugin returned. The original header and `M73` values can be stale. Core neither corrects them nor injects a second set. Use the structured estimates, not the embedded values, when presenting estimates for the edited result. |
| Thumbnails | Preserve the bytes unless the plugin changes them. A retained image is an illustration from the original export, not a preview regenerated from edited moves. |
| Embedded config block | Preserve the bytes unless the plugin changes them. The block describes the original slicing configuration, not settings inferred from edited commands. The analyzer uses the resolved slice settings; changing the block does not reconfigure analysis, the project, or the plugin selection. |

No attachment, empty selection, or a selection with no declared final hook takes
only the existing step-selection check at this boundary. It uses the original
export path and incurs no new buffering, copying or analysis. Output bytes for
an unattached slice must match the prior implementation, even for projects
with plugin keys. Output from an active plugin makes no OrcaSlicer parity claim.

## Verification

Write public-interface tests before implementation. Use synthetic slice input
and Rust hooks attached via `SlicerContext::with_plugin_session`.

1. Chain two selected final hooks, with registration order different from
   selection order, so the second edit depends on the first. Check that the
   first sees finalized output, then compare the exact expected bytes on
   buffered and sink routes, the byte count, and an ordinary no-edit call.
2. Insert a line and make an observable motion/time edit. In processed output,
   find the edited move by its coordinates and its line in the returned bytes;
   check the time estimate changes while the retained `M73`, estimate header,
   thumbnail and config comments are not rewritten. Supply a thumbnail through
   the existing slice context in that fixture. Cover a replacement with CRLF
   or an unterminated last line.
3. After a valid edit, have a later capability return invalid UTF-8, a wrong
   edit, or an execution error; exercise cancellation as well. Assert the
   public error and no publication to a caller sink. Exercise archive rejection
   through a public archive-producing route without dispatching the final hook.
4. Run the existing unattached fixture with fixed generation inputs. It
   compares the buffered and sink routes; write its bytes to an external
   artifact and compare them byte-for-byte and by SHA-256 with the prior
   baseline. Retain the focused nextest results and the native and wasm32
   Clippy and formatting results. Do not change the OrcaSlicer parity suites.
