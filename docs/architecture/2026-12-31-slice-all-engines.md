# Slice all with several engines (design)

Design only; no code. Current ownership of results:

- **Preview, static data:** `processedResult` transfers G-code, vertex/option/color
  arrays, layer tables, filament legend, estimation and center of mass to the
  page (`web/packages/ares-wasm-js/src/workerViewer.ts:95-212`, especially
  `:107-159` and the transfer list `:182-204`); `PreviewPage` renders that
  `slice.toolpaths`/`slice.gcode` without asking the engine
  (`web/app/src/preview/PreviewPage.tsx:87,102,131-140,168-177,203-215`).
- **Preview, dynamic:** `viewColors` (`PreviewPage.tsx:50`), `viewRange`,
  `movesSlider`/`movesHigher` (`web/app/src/preview/MovesSlider.tsx:114,130`),
  `prepareViewerTextures` and `exportToolpathsObj` read the engine's retained
  `VertexBuffers` (`workerViewer.ts:32-34`, `:240-328`), one per plate in
  `plateViewers` (`:47-51`, `:83-86`), stored when a plate is sliced
  (`worker.ts:446,484`). Selecting a plate calls `plater.preview`
  (`web/app/src/state/plates.ts:23-39` -> `platerSliceExportMethods.ts:120-122`
  -> `worker.ts:573-574` -> `activatePlateViewer`).
- **Estimation:** parsed once from `SliceOutput.estimation`
  (`workerViewer.ts:109,148`); the page reads `toolpaths.estimation` in
  `Legend.tsx:93,156,163,215-219`, `PreviewPage.tsx:213` and
  `AllPlatesStats.tsx:25-45` (the latter calls the pure `allPlatesStats`
  formatter, `worker.ts:120-121`). It can be handed over with `SliceResult`;
  no engine needs to stay alive for it.
- **Export all G-code:** reads `plateSlices[index].gcode` in page memory
  (`web/app/src/state/gcodeExport.ts:27-36`); can be handed over, no engine
  needed.
- **Export plate sliced file:** `exports.ts:163-189` passes plate ids and
  G-codes to `plater.exportSlicedFile` (`platerFileExportMethods.ts:17-29,32-52`
  -> `worker.ts:526-541` -> `PlaterSession.export_sliced_file`,
  `crates/ares-wasm/src/plater/export.rs:95-111`). The core reads the retained
  per-plate `WindowSliceSnapshot`s from `PlaterSession.window_slices`
  (`crates/ares-core/src/plater/save.rs:103-107,109-176`;
  `crates/ares-core/src/plater/session.rs:40-41`), stored at the end of each
  slice (`crates/ares-wasm/src/plater/slice.rs:43-45,137-139`). The engine
  that sliced a plate therefore owns data this export needs; another engine
  cannot export it without a snapshot transfer.

**Engines alive or hand-off.** Hand-off already covers G-code, estimation and
the static preview; dynamic preview and sliced-file export need the slicing
engine (its `VertexBuffers` and `WindowSliceSnapshot`). The simple prototype is
to keep one engine per assigned plate alive for the project session and route
`preview`, `viewColors`, `movesSlider`, `movesHigher`, `exportToolpathsObj`
and sliced-file export to the owning engine. Keeping all four engines alive
costs the measured 1.47-1.68 GB of wasm memory and 2.47-2.56 GB RSS versus
1.60-1.96 GB for one; a hand-off API would need to serialize `VertexBuffers`
and `WindowSliceSnapshot` out of wasm (~150-250 lines Rust/WASM plus TS) and
would let idle engines die after their result is copied.

**Edit during slicing / cancel.** `slicePlates` slices plates in a sequential
loop (`actions.ts:286-415`) and only checks `superseded()` after an awaited
slice (`:314-322,375-380`); worker requests are serialized by `workerQueue.ts:8-35`,
so an edit does not interrupt the running slice. Edits drop cached viewers
(`workerViewer.ts:73-81`; `worker.ts:585-601`; `platerEdit.ts:355-373`). With
several engines, an edit or a new slice must stop dispatching plates, terminate
or cancel in-flight engines (`WorkerClient.terminate`, `workerClient.ts:150-153`
is the only abort today) and discard late results; terminating frees memory as
measured in 2c.

**Phones and engine limits.** Budget from the measured per-engine wasm memory
(369 MB for the equal four-plate project, 784 MB for the different one) and
`navigator.hardwareConcurrency` / `navigator.deviceMemory` (the latter is not
available in Safari/iOS, so treat it as unknown and be conservative). Proposal:
1 engine on phones/coarse-pointer devices unless `deviceMemory >= 8` and
`hardwareConcurrency >= 8` and the project is small (then at most 2); 2 engines
when `hardwareConcurrency >= 4`, `deviceMemory >= 4` and at least 2 nonempty
plates; 4 engines when `hardwareConcurrency >= 8`, `deviceMemory >= 8`, at
least 4 nonempty plates and the estimated per-engine memory fits half the
device budget (fall back to 2 when it does not); always cap by nonempty plate
count.

**Proposal and cost.** Implement a small `PlateSlicePool` on the page that
starts up to N normal engine Workers (project bytes + catalog copied per
Worker), hands out plates dynamically, keeps each Worker alive while the
project is open, and routes preview/export calls to the Worker owning the
plate; keep G-code/estimation/static preview hand-off as today. Add an explicit
cancel/generation path that terminates extra Workers on edit or resupersede,
and use the hardware/memory rule above. Cost: roughly 300-500 lines in
`@ares-slicer/wasm` (pool/protocol/client routing), small app changes in
`actions.ts`/`plates.ts`/`exports.ts`, and optionally ~150-250 lines of Rust/WASM
snapshot transfer to let idle engines hand off sliced-file export and die. The
existing single-engine path and its tests stay unchanged.
