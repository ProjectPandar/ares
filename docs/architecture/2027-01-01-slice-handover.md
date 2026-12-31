# Slice hand-over between engines

Status: specification for the first slice of multi-engine "Slice all". The main
engine stays the only owner of the opened project and of every result. Helper
engines receive the project bytes, catalog and slice request, slice single
plates, hand their plate result over to the main engine and are terminated when
the run ends.

## Boundary

The hand-over carries exactly the two engine-held results that today live only
in the engine that sliced the plate:

- **Preview input.** `VertexBuffers` retains a libvgcode `ViewerImpl`; a
  `ViewerImpl` is not itself serialisable. The hand-over carries the input that
  the normal wasm slice path gives to `ViewerImpl::load` (`ViewerImpl.cpp:985`,
  `GCodeInputData`): the converted `PathVertex` list as one flat `Uint32Array`
  (19 little-endian words per vertex: 16 `f32` bit patterns for position,
  height, width, feedrate, actual feedrate, mm³/mm, fan speed, temperature,
  normal and stealth times, layer duration, pressure advance, acceleration and
  jerk; `gcode_id`; `layer_id`; packed role, move type, extruder id and colour
  id), both RGBA palettes as `Uint8Array`s (`tools_colors` and
  `color_print_colors`) and the `spiral_vase_mode` flag. The accepting engine
  decodes that input and calls `ViewerImpl::load` in the ordinary path; no
  `ViewerImpl` state, colour cache or JSON is transferred.
- **Window slice snapshot.** `WindowSliceSnapshot` is the package fact set
  stored for `Plater::export_gcode_3mf` (`Plater.cpp:19666-19749`) after a
  successful window slice. Its fields are serde-derived and encoded with
  postcard (`to_allocvec`/`from_bytes`), which keeps every `f32`/`f64` bit; no
  magic number or version is carried because both engines are the same build in
  the same page. The three static strings (`json_bed_type` and the two nozzle
  volumes) are `Cow<'static, str>`. Session slices use
  `ArchiveSource::saved(SavedArchiveConfig::Secure)`, so the plain-model and
  arranged-layout options are absent; those two fields are skipped by serde and
  a snapshot carrying either non-session value is refused in one place before
  encoding instead of losing it. No JSON is used for the snapshot.

The wasm session exposes `enableSliceHandOver`, `takeSliceHandOver(plate)` and
`acceptSliceHandOver(plate, handover)`. `enableSliceHandOver` is called only on
helper sessions before slicing; ordinary sessions keep today's memory because
they never retain the preview input. `takeSliceHandOver` removes both the
preview input and the stored snapshot for the plate from the helper session and
returns a plain JS object with transferable typed arrays:
`{vertices, toolColors, colorPrintColors, spiralVaseMode, snapshot}`. The
caller transfers those buffers to the main engine and calls
`acceptSliceHandOver(plate, handover)`, which stores the decoded snapshot in the
main session's window-slice map and returns a `VertexBuffers` loaded from the
preview input. The main engine's existing `preview`, `viewColors`,
`movesHigher`, `exportSlicedFile` and `exportToolpathsObj` callers do not change.

## Memory and lifetime

The main engine's session gains only the snapshot it would have stored had it
sliced the plate itself, plus the returned `VertexBuffers` retained for that
plate exactly as today. The helper session's captured preview input is removed
by `takeSliceHandOver`; the helper is terminated after the run, so its wasm
memory is released. A snapshot or preview input is never kept by both engines
after the hand-over.

## Verification

Two sessions load the same three-plate project (plate 2 prints a prime tower
and has a colour-change custom G-code). The helper session slices plate 2,
takes the hand-over, and the main session accepts it while also slicing plate
1 itself. The main session's `exportSlicedFile` bytes for plate 2 and for all
ready plates, `viewRange`, two `viewColors` preparations (the same colour
byte range, RGBA range and colour-range JSON), `movesSlider` (stops and G-code
id range), the move-slider range/thumb/enabled queries and
`exportToolpathsObj` ZIP bytes are compared byte for byte with the same main
session slicing plate 2 itself.

## Measurement

One hand-over of the biggest browser-table project (`bunny.3mf`) and of
`benchy.3mf`, measured in the native `ares-wasm` test build (opt-level 2 for
`ares-core`/`ares-vgcode`; the JS `takeSliceHandOver`/`acceptSliceHandOver`
typed-array copies are additional memory copies on wasm):

| project | bytes | snapshot bytes | vertex bytes | vertices | palettes | take ms | accept ms | total ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| bunny | 146,890,935 | 61,055 | 146,829,872 | 1,931,972 | 4 + 4 | 0.039 | 420.736 | 420.775 |
| benchy | 18,068,581 | 61,057 | 18,007,516 | 236,941 | 4 + 4 | 0.122 | 50.166 | 50.289 |

`take` moves the captured flat buffers and encodes the snapshot; the preview
encoding runs during the helper slice capture. `accept` decodes the snapshot
and preview and calls `ViewerImpl::load`, which is almost all of the accept
time. The bunny hand-over is 140.1 MiB (19 words per vertex); the snapshot is
61 KiB.
