# Profile-Sliced Custom G-code Overview Parity

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundary

- **Upstream:** `OrcaSlicer/src/slic3r/GUI/GCodeViewer.cpp:4477-4546` (`GCodeViewer::refresh_render_paths` / legend custom G-code overview).
- **Behavior:** Every GUI slice path (`sliceProjectPlateProcessedWithCatalog`, `PlaterSession::sliceProcessed`, `PlaterSession::sliceWithProfilesProcessed`, `ResidentProject::slice`, and `sliceWithProfilesProcessed`) populates the legend Custom G-code overview from the sliced plate's custom G-code records (`Model::plates_custom_gcodes`).
- **Gap:** `ares_core::slice_with_profiles_processed_validated` returned only `ProcessedGCode`, causing `ares_wasm::slice_with_profiles_processed` to construct `SliceOutput::from_processed(output)` without `.with_custom_gcodes(&custom_gcodes)`. As a result, `SliceOutput::customGcodeOverview()` returned `[]` for 3MF projects containing pause, color-change, or custom G-code events when sliced through `sliceWithProfiles`.
- **Destinations:**
  - `crates/ares-core/src/profiles/entry/validated.rs` (extracted validated helper using existing `project_slice::slice_source_with_custom_gcodes` while keeping `crates/ares-core/src/profiles/entry.rs` under 400 LOC)
  - `crates/ares-core/src/profiles/{entry.rs,mod.rs}` & `crates/ares-core/src/lib.rs` (expose `slice_with_profiles_processed_validated_with_custom_gcodes`)
  - `crates/ares-wasm/src/profiles.rs` (wire `.with_custom_gcodes(&custom_gcodes)` into `slice_with_profiles_processed`)

## Included vs Deferred

- **Included:** Returning the sliced plate's `Vec<CustomGCodeItem>` alongside `ProcessedGCode` on the validated profile slice path and wiring it into `ares_wasm::slice_with_profiles_processed`.
- **Deferred:** No changes to CLI profile slicing or `PlaterSession` (which already attaches `self.custom_gcodes(plate)`).
