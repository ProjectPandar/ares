# Slice cancellation through the print pipeline

The engine's `CancelToken` is polled by `SlicerContext::check_canceled()` and
by the parallel loops. This record covers the checks that let a browser cancel
answer within 0.5 s for a 1,000,000-triangle project and where the original
checks the same loops.

## Measured phases (native first)

`sphere-1m.3mf` (1,000,000 triangles), release CLI with `--progress`,
CPUs 48-51:

| step (status mark) | seconds |
|---|---:|
| project load + profile refresh + classic prelude before `Slicing mesh` | 6.975 |
| `Generating walls` (status 15 → 25) | 1.508 |
| `Generating infill toolpath` (35 → 50) | 1.695 |
| `Checking support necessity` (50 → 71) | 0.145 |
| `Generating skirt & brim` (70 → 75) | 0.922 |
| `Generating G-code` (80 → end) | 0.703 |
| total | 11.968 |

In the browser the same slice takes 31.8 s; a cancel requested 3 s after the
start was answered only at 31.8 s, 28.8 s later, because the prelude had no
check on the session token. The prelude's per-layer work (`anchor_bridges`,
`overhangs`, `clip`, `redistribute`, group preparation, classic prelude) used
fresh `CancelToken::new()` values or had no check inside its loops, so the
cancel was not observed until the first check after the prelude.

## Checks added and their original places

| Ares loop | check | original |
|---|---|---|
| `perimeters/anchor_bridges.rs` per-layer anchor pass | session token | `PrintObject.cpp:521-530` (`anchor_bridges_in_neighbours`, `throw_on_cancel` inside the range and after) |
| `perimeters/groups/overhangs.rs` per-group overhang clipping | session token | `PrintObject.cpp:573` / `:631` (`Layer::make_perimeters` per layer) |
| `perimeters/groups/clip.rs` per-record outside clipping | session token | `PrintObject.cpp:631` (per layer `make_perimeters`) and `:665` |
| `perimeters/groups/redistribute.rs` per-group fill redistribution | session token | `PrintObject.cpp:665` / `:674` |
| `perimeters/context.rs` object/region/layer preparation and `groups::prepare`/`merge` | session token | `PrintObject.cpp:622`, `:631`; `PrintObjectSlice.cpp:901`, `:955` |
| `perimeters/preflight.rs` flow preflight loops | session token | `PrintObject.cpp:622` / `:631` |
| `perimeters/classic/preflight.rs` object/record validation loops | session token | `PrintObject.cpp:622` / `:631` |
| `perimeters/classic/prelude.rs` record, lower-series and surface loops | session token | `PrintObject.cpp:631`, `:843`, `:866` |
| `gcode_emit/motion/auto_lift.rs` overhang expolygons | session token | `PrintObject.cpp:843-848` (overhang cache per layer) |
| `gcode_emit/layers/entry_builder.rs` lower boundary index build | session token | `PrintObject.cpp:866` / `:919` |
| `gcode_emit/brim.rs` brim preparation per object | session token | `Print.cpp:4173`, `:4203` (skirt/brim hull loops) |
| `gcode_emit/layers.rs` entry builder construction | session token | `GCode.cpp:4693` (per-layer G-code) |
| `slicedata/capture.rs` capture per object | session token | `GCode.cpp:4943`, `:4995` |
| `perimeters.rs` groups clip/redistribute calls | session token | `PrintObject.cpp:665`, `:674` |

`mesh_slicer` already checks the token in the triangle-range loops
(`TriangleMeshSlicer.cpp:618`, `:1049`, `:1630`, `:1690`, `:2036`, `:2166`)
and `raw_intersections` passes it to every volume slice
(`PrintObjectSlice.cpp:124`, `:160`, `:253`, `:264`). The new checks are in the
prelude loops that run before those status marks and in the later G-code emit
loops that still used a fresh token.

## Project reload inside the slice

Ares slices a saved project from its bytes and reloads the archive during the
slice preparation (`ProjectInput::load`), while the original has the project
already loaded. The reload is therefore wrapped with the session token
(`project::with_load_cancel` in `slice_plate_to_sink`) and the XML event loop
checks it every 1024 events (`project/xml/expat.rs::run`); archive phases check
it before and after `graph::load` and `assemble::project_domain`
(`project/load.rs`), returning `SliceError::Canceled`. This is the phase that
the 1,000,000-triangle reload spends its time in.

## Browser result

Browser, wasm release, CPUs 48-51: `sphere-1m.3mf`, cancel 3 s after the
slice call: promise rejected 4.85 ms after the cancel; main worker free for the
next request 13.1 ms after the cancel. Before the prelude/load checks the same
abort was answered after 28.8 s. The one-and-four-engine equality test still
passes on the new wasm (SLICE_ALL_SECONDS one 6.4 s, four 4.95 s; G-code,
statistics and previews byte-equal).
