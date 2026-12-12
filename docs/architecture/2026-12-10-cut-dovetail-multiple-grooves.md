# Port multiple Dovetail grooves and Gap spacing

Redo of the accepted Dovetail Count/Gap chain `2987e26564f8a7e4c8af64987ecaf8619e8d263c..4de97bf30e8bd294803e7fff3ebc4c8b33ad1dde`, accepted 12-11 10:40.

OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` exposes Dovetail Count and Gap in the Cut gizmo. `GLGizmoCut.hpp:140–143` initializes Count to `1` and Gap to `10.f`. `GLGizmoCut.cpp:2955–2967` exposes Count in the range 1–100, enables Gap when Count exceeds one, and displays the resulting spacing. `GLGizmoCut.cpp:2711–2754` computes the Gap input range from the plate size.

The preview constructs each Dovetail in `GLGizmoCut.cpp:844–873`. For groove `i`, it uses the centered factor `-(count - 1) / 2 + i` and offsets the groove by that factor times Gap plus twice the outer slot extent. `GLGizmoCut.cpp:3436–3471` admits the final pose when the flap width fits and each preview line intersects a selected non-modifier solid. Multiple grooves contribute four line checks per groove. The committed dispatch at `GLGizmoCut.cpp:3634–3637` passes Count and Gap to `Cut::perform_with_groove`.

The core destination is `crates/ares-core/src/plater/cut/groove.rs`, `crates/ares-core/src/project/domain/cut/groove.rs`, and its admission module. `CutUtils.cpp:651–731` is the geometry boundary: it repeats the cut for each groove, centers each groove with `-(count - 1) / 2 + i`, isolates neighboring regions, applies the two flap and tolerance cuts, and merges each groove's retained pieces into the upper and lower outputs. `CutUtils.cpp:779–791` defines the groove width used by that spacing. The Rust port must preserve the existing final-frame, selected-solid, tolerance, placement, object metadata, and indexed mesh behavior while adding the repeated-groove dispatch.

## Included

- Carry `count` and `gap` through the public TypeScript and WASM cut request into the core Dovetail value.
- Validate Count at the public WASM boundary in the GUI range 1–100. Do not add a Gap limit or any other new Count/Gap restriction.
- Check all four groove admission lines for every submitted groove, using each groove's upstream centered offset and the existing selected-solid ray semantics.
- Repeat the upstream groove construction for Count 1–100 with the submitted Gap, including neighboring isolation cuts, tolerance cuts, merge, and the existing two-object placement and metadata behavior.
- Retain Count 1 with the default Gap as the unchanged control.

## Deferred

Preview rendering and GUI interaction remain upstream behavior outside this API slice. Alternate After Cut choices, connectors, painted features, multipart solids, modifiers, and other cut modes remain deferred. The cut probe checks every groove's preview lines and passes Count and Gap to `Cut::perform_with_groove`; rebuilding the pinned oracle image to ship the updated probe is deferred.

## Verification

Use the synthetic wide `cut-frustum.3mf` fixture and the pinned Native probe in both official and seeded lanes. Verify Count 1 with default Gap, Count 2 with default Gap, and Count 2 with a changed Gap. Compare admission, indexed meshes, transforms, cut metadata, reopened projects, and complete normalized G-code against Native. Verify that Count 2 changes both output members and that changing Gap at Count 2 changes both members and their complete streams. Verify public boundary rejection for Count below 1 and above 100 without editing the scene or archive. Run focused web tests, `cargo fmt --check`, workspace Clippy, and the WASM target check.
