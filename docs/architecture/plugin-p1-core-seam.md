# P1: Slicing pipeline plugin seam

Proposal for [ARD-0112](ard-0112-plugin-host.md). The [hook catalog](../plugin-system.md#hook-catalog)
locates future extensions; it does not grant those write capabilities in P1.
Source citations below refer to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Ares citations describe the producers and consumers at `3f05432c4`, before hooks exist.

## Decision: first slice of the interface

**Proposed:** expose all 13 upstream callbacks at their producer seams. Port the upstream
surface edits at `posSlice` and `posPrepareInfill` and the whole-file edit at
`psGCodePostProcess`; the other callbacks observe, but cannot edit, their own step results.
Keep reusable checkpoints in an explicitly attached session only. Start with a loadable
WASM adapter, not a JS engine or automatic file watching.

**Alternatives:** ship only a perimeter observer and the final text hook first, naming the
other steps without dispatching them; this is smaller but does not port the complete firing
seam. Or expose the catalog's structured path/plan mutations now; that requires new
invariants in the slicer outside the upstream surface-edit seam. A one-shot-only adapter
would avoid retaining state but could not preserve earlier steps on plugin replacement.
Retaining steps for every slice instead would charge callers that do not use plugins.

## Core interface and lifecycle

`crates/ares-core/src/plugin.rs` owns the public `SlicingPipelineStep` enum,
`SlicingPipelineHook` trait and the request/edit types, exported from `ares_core::plugin`
(`lib.rs`). The enum maps one-for-one to `libslic3r/Print.hpp:132–138`; its Rust names are
listed below. Enum discriminants are not a guest ABI. A plugin implements a synchronous
`run(&mut self, input: HookInput<'_>) -> Result<HookEdit, PluginError>`. The input is
stage-typed and borrows the data for that call. The edit is `Unchanged`, a replacement
for specified region/layer slices or prepared fill surfaces, or a replacement for the
final G-code bytes. A mismatched edit is an error. Do not export internal `Prepared*`
records, mutable graph references, or a WASM or JS type. Core checks edits before replacing
stage data: valid polygons and surface attributes, existing object/region/layer slots,
and valid UTF-8 for replacement G-code. It does not police G-code commands.

The caller supplies a registry of capability references, declared steps and hook
implementations to an opt-in `PluginSliceSession` in the same module. A plugin-aware plate
slice (including a sink form) consumes that attachment at the existing preparation and export
spine (`crates/ares-core/src/project_slice.rs:196–293,341–353`); it is not a second slicer.
Existing public slice entry points do not create a session. This replaces the injected
function in `Print.hpp:1061–1064,1491–1496` without introducing its process-global setter.
As in `Print.cpp:3272–3275`, dispatch is active only when an attachment exists and the
resolved `slicing_pipeline_plugin` list is nonempty. Loading or opening a project does not
resolve runnable instances or execute hooks. An active selection that cannot be resolved
returns an error rather than silently producing an unmodified slice.

Core dispatches once per recomputed print object (one geometry result, not each placed copy),
or once per print-wide result for the plate. Run serially in stable object order after
parallel work joins, and in selection order within each invocation. Call only declared
steps; each selected capability sees accepted edits from previous capabilities in that step.
No callback for inactive, skipped, shared-without-recompute or cached results. Do not publish
partially edited checkpoints or output on cancellation, traps or invalid edits. `HookInput`
includes the stage, immutable identities and nominal layer facts where applicable, the
coordinate scale for geometry and resolved plugin options for that capability. Do not give
the guest the project file, arbitrary config strings, a user filename or the model graph.

### Hook placement and payloads

Upstream unqualified files here are under `src/libslic3r/`; Ares paths in the third column
are under `crates/ares-core/src/project_slice/` except `project_slice.rs`, which is beside
that directory. In-pipeline object calls follow `Print.cpp:3419–3423`: the step was not done
before the calculation and completed in this pass.

| Rust step (upstream value) | OrcaSlicer call site | Ares producer seam | P1 view and edits |
| --- | --- | --- | --- |
| `Slice` (`posSlice`) | `Print.cpp:3425–3442`, after `slice()` and before the untyped backup | `compensation.rs:195–252`, after polyholes, before publishing the raw backup; before `perimeters.rs:32–37` consumes the result | Region slice contours and holes at existing planes. Replace a region/layer's polygon set (including additions or removals). Rebuild affected merged slices and bounds and make the untyped backup from the edited regions; preserve untouched and source-volume data. Walls and all later consumers see this result. |
| `Perimeters` (`posPerimeters`) | `Print.cpp:3446–3451`, after `make_perimeters()` | `perimeters.rs:90–115`, after materialization and redistribution, before infill prep | Wall extrusion paths with role, points and bead dimensions by region and layer. Read-only. |
| `EstimateCurledExtrusions` (`posEstimateCurledExtrusions`) | `Print.cpp:3456–3464`, after `estimate_curled_extrusions()` | `project_slice.rs:277–282`, after `curl_estimation::estimate` | Per-layer curled lines, endpoints and estimated height. Read-only. |
| `PrepareInfill` (`posPrepareInfill`) | `Print.cpp:3467–3476`, after `prepare_infill()` and before `infill()` | `project_slice.rs:259–264`, after `prepare_infill/combine_infill.rs:11–28` and before top-surface capture and fill generation | Prepared region fill surfaces (polygons, supported classifications, bridge angle and thickness attributes). Replace a region/layer's surface set. Use the edited surfaces for fill grouping and the travel top-surface view. Keep the Lightning and adaptive caches prepared before this callback. No wall or layer-schedule edits. |
| `Infill` (`posInfill`) | `Print.cpp:3476–3478`, after `infill()` | `fill_entities/generate.rs:345–355`, after fill collections are complete and before ironing; expose the joined object result on the attached path | Ordinary fill extrusion collections by layer and region. Read-only. |
| `Ironing` (`posIroning`) | `Print.cpp:3488–3491`, after `ironing()` | `fill_entities/generate.rs:354–382`, after `append_spans` and before local simplification; expose the joined object result on the attached path | Ironing extrusion collections by layer and region. Read-only. |
| `Contouring` (`posContouring`) | `Print.cpp:3499–3506`, for objects needing Z contouring | `project_slice.rs:266`, completed object results of `contour_z.rs:11–59` | Contoured wall/fill paths for objects where the stage ran. Read-only. |
| `SupportMaterial` (`posSupportMaterial`) | `Print.cpp:3512–3543`, serial dispatch after support join and belt brim generation | `project_slice.rs:274–279`, after `support_material/project.rs:31–51,388` returns and before islands and scheduling consume support | Installed support layers, footprints and support paths. Read-only. Ares generates belt brim later in `gcode_emit/layers/schedule.rs:134–145,200–210`; it is not part of this view. |
| `DetectOverhangsForLift` (`posDetectOverhangsForLift`) | `Print.cpp:3545–3551`, after `detect_overhangs_for_lift()` | `gcode_emit/motion/auto_lift.rs:31–93`, after per-object detection and before `gcode_emit/orchestration/state.rs:124–125` installs `AutoLift` | Overhang polygons by layer where auto-lift detection ran. Read-only. Not the earlier status notification. |
| `WipeTower` (`psWipeTower`) | `Print.cpp:3598–3629`, on completion of the print-wide step, including tool-order-only cases | `gcode_emit/layers/schedule.rs:324–362`, after tower materialization and completed tool order, before adhesion consumes the plan | Tool order and optional tower transitions, including resulting purge paths. Read-only. |
| `SkirtBrim` (`psSkirtBrim`) | `Print.cpp:3642,3895–3909`, after the skirt, brim and first-layer hull are final | `gcode_emit/orchestration.rs:36–72,113–120`, after the plans and first-layer bounds but before their use in export | Print-wide skirt and brim plan (including the scheduled belt brim when present) and first-layer bounds. Read-only. |
| `SimplifyPath` (`posSimplifyPath`) | `Print.cpp:3918–3926`, after `simplify_extrusion_path()` and not for cache-loaded results; `PrintObject.cpp:1058–1114` covers all three simplifiers | Join `project_slice.rs:281` (object paths) with `gcode_emit/orchestration.rs:79–86` (support/raft). Dispatch once per completed object after the skirt/brim callback at `gcode_emit/orchestration.rs:120`, before emission | Simplified wall, fill and support extrusion paths for that object. Read-only. No independent arc-fit edits. |
| `GCodePostProcess` (`psGCodePostProcess`) | `src/slic3r/GUI/PostProcessor.cpp:266–313,498–506`, after scripts on the exported file | Finalized bytes from `gcode_emit/orchestration_finish.rs:3–50` and `gcode_emit/processor.rs:252–331`, before publishing to the caller | The whole plate's exported G-code, no object or file identity. Replace the full UTF-8 byte string to add, remove, reorder or modify commands and comments. |

Use Ares's producer order, not the enum order. Curl currently needs ordered walls and runs
after infill and support; lift detection currently runs while building the emitter state, after
scheduling and adhesion. Do not reorder those computations to mimic upstream observation order.
For infill and ironing, make the existing joined results observable at the two boundaries on
the attached path; the inactive path keeps the fused layer generation. The existing
`Prepared*` stages remain implementations of the corresponding upstream producers, not
an additional public graph or a replacement slicing pipeline.

`PrintObject.cpp:788–794,3339–3365` computes the Lightning generator and adaptive
inputs in `bridge_over_infill`, before the final infill combination and the hook.
`PrintObject.cpp:813–827` then passes the existing generator and octrees to `make_fills`.
The Rust hook edits the surfaces consumed there, not those earlier caches.

Only a declared, selected post-process hook uses an intermediate byte buffer for finalized
export. Run callbacks on that buffer before handing bytes to `GCodeSink` or returning them.
For processed callers, derive moves, line offsets and available estimates from the edited
bytes with analysis only; do not rerun the writer, inject progress again, or pass through the
pre-edit processor result as current. Embedded totals, progress and thumbnails remain as
written unless the plugin changes them. P1 does not combine this text hook with sliced-3MF
export; an active post-process selection on that route is unsupported, not silently skipped. Ares has no equivalent supported script
execution in this path (`project_slice/validated.rs:11–28`); this does not add it.

## Configuration and invalidation

Reuse existing preset/project fields; do not create a second config namespace.

| Key | Upstream source and meaning | Ares source for the seam |
| --- | --- | --- |
| `slicing_pipeline_plugin` | `PrintConfig.cpp:6013–6020`, `PrintConfig.hpp:2070`: ordered slicing-pipeline capability names | Resolved process settings from `options/process_options/print_source.rs:28`. |
| `plugins` | `PrintConfig.cpp:6007–6011`, `src/slic3r/plugin/PluginHooks.cpp:75–86`: dynamic `name;uuid;capability` manifest | `options/registry/definitions/table/late_tail_final.rs:4`; read from effective project config, not the static process struct. Resolve each selected name against the manifest and caller-supplied capabilities; do not load a binary by name or path from this field. |
| `print_plugin_config_overrides`, `printer_plugin_config_overrides`, `filament_plugin_config_overrides` | `PrintConfig.cpp:1300–1313`, `PrintConfig.hpp:2071`, `Preset.cpp:1582,1645,1755–1763`; `src/slic3r/plugin/PluginConfig.hpp:20–32` stores capability id, version and JSON values | `options/process_options/print_source.rs:29`, `options/printer_options/remaining.rs:43`, `options/filament_options/preset_source.rs:7`. Read the resolved print and printer scopes and the relevant resolved filament slots; match by capability and version, not display name. Validate typed declarations, apply defaults and range/enum constraints, and pass only resolved values in their declared scopes. No change to wire formats. |

Use the effective configuration seam in `project/effective_config/phases.rs:31–85`, after
project/preset overlays and normalization, before an attached slice reuses any result.
`PrintApply.cpp:1646` routes config diffs to `Print.cpp`: `plugins` alone invalidates
export (`:302–304`); selector and print-override changes invalidate `posSlice` (`:484–505`).
Dependency propagation is in `PrintObject.cpp:1875–1917` and `Print.cpp:666–672`.
Preserve the manifest-only export effect when resolved capability bindings are unchanged.
For an active change to bindings, selection, content, declared steps or resolved values
(including printer/filament overrides), use ARD-0112's more precise rule: compare the
ordered capability identities and options per step. Invalidate from each changed hook in
the old **or** new selection and transitively through its consumers; retain unaffected
predecessors. A late-only change must not redo earlier object geometry. Removing a plugin
must remove its previous edits.

Today `project_slice.rs:247–293` consumes fresh stages. The opt-in session retains results
from the same producers with enough clean input to rebuild an invalidated step. Include
ordinary geometry/config inputs in reuse decisions; on a normal input change without a
proven dependency boundary, start fresh. Keep accepted edits of unaffected predecessors;
regenerate dirty steps before invoking their hooks. A plugin-edited result is not its own
input on recompute. Retain pristine finalized bytes separately for a post-process-only
change. Record `/data` dependencies with each accepted checkpoint, including paths whose
absence affected the result. Compare them against the next slice-start snapshot before
reuse. Do not persist checkpoints in a project or reuse them across unrelated plates.

## Host skeleton and attachment

P1 adds `crates/ares-plugin-host` to `Cargo.toml` workspace members and moves it from
candidate to active in `AGENTS.md`. It depends on `ares-core`, not the reverse. The P1
adapter accepts explicitly supplied core-module WASM bytes and a capability declaration
and implements `SlicingPipelineHook`. Use a bounded byte-buffer encoding in the host as a
projection of the typed core interface, not a second slicing interface. Both native and
browser adapters attach at the same slice seam. Native uses Wasmtime on Linux, Windows and
macOS. The web build uses browser WebAssembly inside the slicing worker (`wasm-bindgen`/
JS bindings in the host, no Wasmtime there). The
[metering follow-up](../plugin-runtime-spike.md#metering-follow-up) measured both engines
trapping after 71 increments at a budget of 1,000 and enforcing the same page maximum.
That prototype is not a production sandbox.

Enforce [sandbox rules 10–15](../plugin-system.md#plugin-rules) on the hosted path:

- Validate a common, bounded module subset and import allowlist before instantiation. No
  ambient WASI, network, clock, randomness, threads/shared memory, real filesystem, or
  user or machine identity. Reject start sections; guest code executes only inside a
  declared hook during slicing. Do not let mutable guest state leak between invocations.
- If a capability uses file imports, expose only its own virtual root: read-only
  `/package` (part of its content hash) and private, size- and count-limited `/data`.
  Resolve relative guest paths under the chosen area; reject absolute paths, traversal
  and links. The adapter supplies storage; `/data` is never shared or put in a 3MF.
- Fix the `/data` read snapshot for the slice. Stage writes for visibility on the next
  slice, commit them on success, and include hashes of files read in the next identity
  comparison. Use the original module/package content identity, not an engine artifact.
- Instrument once before instantiation using the shared parser/encoder path: the same
  straight-line segment debits and linear memory maximum on both engines, not engine fuel.
  Use a deterministic per-invocation budget and portable limits for auxiliary resources
  (stack/call depth, tables, buffers and host allocations). Fuel counts guest instructions,
  not wall time; bound bulk operations and imports separately. Normalize fuel exhaustion
  to a stable `PluginError` reason carried by `SliceError`, with capability and step, not
  an engine trap string. Canonicalize NaN payloads at the guest boundary. The portable
  module subset must also exclude engine-dependent numeric results, including operations
  that can expose a noncanonical intermediate NaN unless the host normalizes it first.
- Filter dispatch by declared steps before projecting payloads. JS loading is deferred;
  when added it must run on a memory-safe engine or within the WASM sandbox.

The CLI reads explicitly selected plugin files outside core and attaches the resulting
registry before `crates/ares-cli/src/slice_plates.rs:200–240` calls the plate sink interface.
The browser passes module bytes to the slicing worker
(`web/packages/ares-wasm-js/src/worker.ts:86–103,221–242`), where the host is attached at
`crates/ares-wasm/src/direct_project.rs:34–63` or the plater slice calls
(`crates/ares-wasm/src/plater.rs:247–306`). Browser project loading and ordinary CLI
commands attach nothing by default. A session can explicitly replace a capability for a
subsequent slice; automatic detection, reload UI and JS engine choice are later work.

## Byte identity and failing-first tests

With no attachment or an empty selection, the slice exports the same bytes as before,
including when a project retains plugin manifest/override keys. The unattached path does no
plugin allocation, copying, checkpointing, buffering, config decoding or analysis. A single
`Option` check per step boundary is acceptable; do not make producers generic over hook
types just to remove that check. An explicit empty selection takes the same path without
allocating plugin slice state. Prove byte identity with the base comparison below and keep
both existing Orca parity suites unchanged (official and seeded), with reference checks
enabled. Output with an active plugin makes no OrcaSlicer parity claim.

Write public-interface E2E cases before their implementations, in vertical slices:

- `rust_plugin_edits_prepared_fill_before_toolpath_generation`: a test-only Rust
  capability implements the core trait and empties one eligible region/layer's prepared
  fills in a synthetic plate. Inspect final commands for the corresponding extrusion
  change while its walls and untouched layers remain. A read-only perimeter callback can
  check the input associated with the same object; there is no hosted runtime in this case.
- `replacing_a_post_process_plugin_reuses_geometry_and_removes_the_old_edit`: use the
  attached core session, replace a final-byte marker plugin and slice again with the same
  inputs. Check the plugin-facing perimeter callback does not run again, the new marker
  occurs once, and the old one is absent. Clearing the selection restores pristine bytes.
- `wasm_post_process_plugin_exports_identical_bytes_on_native_and_browser`: supply the
  same minimal module (append a known comment) and synthetic plate through the explicit
  CLI route and the browser-worker route. With identical deterministic generation inputs,
  require the comment and compare the entire byte streams and SHA-256 digests. Check line
  offsets after a text insertion in processed output. Repeat the applicable equality
  assertions with differing slicing parallelism.
- `wasm_fuel_exhaustion_aborts_the_slice_before_publication`: a minimal module exhausts
  the same configured budget in the final hook on both routes. Require the same typed
  exhaustion reason, step and capability, and no published file or byte stream; the
  browser worker must remain usable for a later request.
- `hosted_plugin_reads_only_its_virtual_files_from_the_slice_start`: through the same
  hosted adapters, check that `/package` cannot be written, absolute and traversal paths
  are rejected, and a `/data` write is visible only on the next slice and only to its
  owning capability. A capability with an ambient import cannot start a slice.
- `unattached_slice_ignores_plugin_keys_without_changing_gcode`: slice a synthetic plate
  with populated plugin fields and no attachment; compare full buffered and sink bytes
  against the same request on the spec's Ares base, with generation metadata fixed.
  Include empty selection with an attachment. Generate the base outputs in the test
  procedure, not as committed G-code goldens; do not compare a project with its keys
  removed if config comments serialize those keys.

Retain the fixture sources, repeat commands, output byte hashes and normalized error records
for the native/browser comparison. The parity suites continue to compare unmodified Ares
output to the pinned upstream CLI; the new base comparison proves byte identity even for
plugin config that the upstream CLI does not activate.

## Deferred upstream behavior and extensions

The included slice is `Print::process` dispatch and its selection and recomputation rules,
the two surface edits used at their producing steps, and the GUI's whole-file edit seam
translated to bytes. `src/slic3r/plugin/pluginTypes/slicingPipeline/SlicingPipelinePluginCapability.hpp:11–40`
and `.cpp:42–94` describe the upstream live context; `PluginHostSlicing.cpp:115–363` exposes
writable surfaces but read-only extrusion paths. Do not port Python, the global GUI host,
raw graph/model access, writable merged caches, GUI logging and lifecycle callbacks, or
`PostProcessor.hpp:12–36`'s scripts, file copies, output names or upload targets. The GUI
host is replaced, not wrapped. Upstream cached-output file serialization is not part of
this session-only reuse.

Out of P1: perimeter inset/Z/height/flow/order/duplication (P2), other structured toolpath
and plan edits, extra slice planes, ordered-layer extrusion and emitted-layer text hooks,
plugin samples/SDK, JS execution, automatic watching, embedded plugin modules in 3MF,
generic settings UI, and distribution/signing. Existing option keys are reused now; project
embedding and its hash verification are separate from this opt-in loading path.
