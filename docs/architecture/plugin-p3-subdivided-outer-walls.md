# P3: Bounded Rust subdivided-outer-walls sample

This sample implements the first stage of [subdivided outer walls](../plugin-system.md#subdivided-outer-walls): two passes on one vertical outline, without changing the nominal layer plan. It is a plugin under [ARD-0112 decisions 1, 2, 6 and 7](ard-0112-plugin-host.md#decisions), not a rewrite of OrcaSlicer behavior. With no plugin attached, export bytes stay unchanged. Output made with the sample carries no OrcaSlicer parity claim.

## Seam and scope

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/Print.cpp:3446–3453`, invokes `posPerimeters` after `PrintObject::make_perimeters()`. The sample consumes that existing seam through `HookInput::Perimeters` and `HookEdit::ReplacePerimeters` in `crates/ares-core/src/plugin.rs`. The [independent copy and planar Z contract](plugin-perimeter-copy-planar-z.md) supplies the separate lower pass and ordinary flow at its physical Z. The only new code belongs to the standalone sample package `plugins/subdivided-outer-walls/`; no core or emitter change is part of this sample.

The caller supplies one synthetic 10×10×2 mm vertical prism, one placement, tool and region, one Classic collection of two closed walls per layer, and ten fixed layers of height 0.20 mm including the first. Use a fixed aligned seam, inner-before-outer order and a 0.45 mm outer wall width. Disable top-surface-only and first-layer single-wall reductions, vase mode, contouring, scarf seams, overhang treatment, support and raft. Use no skin or infill in this witness so the two wall roles are unambiguous.

An explicit Rust attachment registers the sample's `PluginCapability` in `PluginSliceSession` and passes it via `SlicerContext` to `slice_project_plate_processed`. The project names the capability in `slicing_pipeline_plugin` and its matching manifest entry in `plugins`; that selection never installs code by itself.

Do not attach this sample to arbitrary projects. The perimeter projection does not establish verticality, closure, collection identity or top-surface-only and vase settings. The caller owns those facts; the callback checks the expected object, layer/region IDs, role, inset, bead height, nominal Z and order before it edits. Do not infer geometry or nominal layer height from a general print's path count or bead height. If this fixture needs wider core behavior, stop rather than add a hook edit or modify emission.

## Edits and visible behavior

Skip the first layer. For each later layer with height `h = 0.20 mm` and nominal top `Z`, set the original outer wall to bead height `h/2` and leave its Z and relative order unchanged. Request one copy at resulting collection position zero, with Z `Z − h/2` and height `h/2`. This yields lower outer, unchanged full-height inner, upper outer. The lower pass runs before any inner wall at nominal Z; the upper pass retains the configured inner/outer order. Neither edit sets a flow multiplier. Core uses each pass's retained width and edited height for ordinary extrusion volume. Both passes preserve the original XY outline, role, inset, region and nominal layer. No extra slice plane, fill change, or text processing is needed.

## Failing-first verification

- Commit the standalone manifest, lockfile, synthetic fixture procedure and public-API E2E before adding the sample. The attached test capability initially returns `Unchanged`. Require successful export and a callback call on the declared fixture, then require the output verifier to fail on the missing subdivision, not on crate loading or project validation. After adding the sample, change only the test adapter's capability binding to the package's capability; the verifier, assertions and fixture stay unchanged.
- With deterministic generation metadata, parse modal XYZ and relative E for actual positive-XY extrusion, separating non-extruding travel and retraction. Require the same nominal layer markers as the unedited output. First-layer walls stay unchanged. On each subsequent nominal layer, require lower outer at `Z−0.10`, inner at `Z`, upper outer at `Z`, and Z in place before extrusion. Compare the outer passes with the unedited outline and fixed seam. Require 0.10 mm bead heights and about 0.526 times the matched unedited outer extrusion per distance, as given by the normal flow model at 0.45 mm width. Inner geometry, physical Z, bead height and extrusion per distance stay unchanged.
- For a byte control, slice the exact same project bytes without a session and with a registered but unselected capability; compare complete exports. Also compare complete no-session exports for identical input and metadata between the core-identical tests-only revision and the implemented package. Retain fixture bytes, full exports, hashes and the parsed wall summary outside the repository. Compare selected bytes at CPU counts 1 and 4. Do not edit the existing staggered sample tests or fixtures.

## Build and distribution

Keep the package outside the root Cargo workspace and release graph. It uses only the public Rust interface in `ares-core`. Verify both standalone samples in the existing Linux Tier 1 non-parity job via `scripts/ci/run-nonparity-tests.sh`: fmt, locked all-target Clippy with warnings denied, and locked nextest. Do not add a platform leg or change the CLI, WASM, Pages, release or parity test inputs. Document equivalent local checks in the package README.

Deferred: arbitrary models or pass counts, general top-surface eligibility, sloped or curved sub-layer outlines, the SDK, hosted Rust or JavaScript versions, and new preview behavior.
