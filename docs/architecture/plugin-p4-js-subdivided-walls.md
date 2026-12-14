# P4 JavaScript subdivided outer walls

The JavaScript sample reproduces the Rust sample on its ten-layer Classic prism. The host projects the existing `Perimeters` callback into JavaScript and translates the result into `HookEdit::ReplacePerimeters`. The public core interface and edit validation stay in `ares-core`. The caller supplies the same geometry and settings required by the Rust sample. This sample uses only that hosted JavaScript perimeter interface, including the `height` and `duplicate` edit fields in the [JavaScript perimeters contract](plugin-p4-js-perimeters.md). [ARD-0112](ard-0112-plugin-host.md#decisions) · [Rust sample](plugin-p3-subdivided-outer-walls.md)

## Attachment and callback

The existing one-shot CLI JavaScript attachment and Worker `jsGCodePlugin` option accept a declaration with `"step": "perimeters"`. Launch the JavaScript callback `perimeters(input, options)` once per core callback in a fresh runner instance. The sample lives at `plugins/subdivided-outer-walls/subdivided.js` with its `declaration.json` beside it, carrying the same capability reference as the Rust sample. For a one-shot CLI slice, pass the two files with `--ares-js-plugin` and `--ares-plugin-declaration`. In the browser, pass the source and declaration text as `jsGCodePlugin: { source, declarationJson }` to `sliceProject`.

`input` and the returned edits use the [JavaScript perimeters contract](plugin-p4-js-perimeters.md): `input` carries callback-local `id`, `layer`, `region`, `role`, nullable `insetIndex`, `z`, `height`, `mm3PerMm` and collection `order` per path, and each edit carries `id` with optional `z`, `height`, `flowMultiplier`, `order` and `duplicate`. The host decodes edits and copies strictly (unknown fields, invalid types and explicit null numeric values are rejected) and core validates IDs, dimensions and collection order before export.

## Edits and scope

The caller supplies the same fixture as the Rust sample: one synthetic 10×10×2 mm vertical prism, one placement, tool and region, one Classic collection of two closed walls per layer, and ten fixed layers of height 0.20 mm including the first, with a fixed aligned seam, inner-before-outer order and a 0.45 mm outer wall width. The callback checks the expected object, layer and region IDs, role, inset, bead height, nominal Z and order before it edits, and rejects paths outside that fixture.

Skip the first layer. For each later layer, set the original outer wall to bead height 0.10 mm with its Z and relative order unchanged, and request one copy with `duplicate: { z, height: 0.1, order: 0 }` where `z` is the nominal layer top minus 0.10 mm. Neither edit sets a flow multiplier. The result is the same edit list the Rust sample returns: a lower outer pass at `Z − 0.10` mm, the unchanged full-height inner wall, then the upper outer pass at `Z`.

Do not attach this sample to arbitrary projects. The projection does not establish verticality, closure, collection identity or the caller-supplied settings, exactly as for the Rust sample.

## Verification

Commit the public export witness before implementing the sample callback: the host test binds the sample files while the JavaScript callback is still a no-op, so a selected slice exports successfully and fails on the difference from the Rust sample, not on loading or validation. After adding the sample, only the sample file changes; the verifier, assertions and fixture stay unchanged.

Compare complete outputs on the same selected project with deterministic metadata. The JavaScript and Rust samples produce byte-identical exports on the fixture, and this equality holds at CPU counts 1 and 4: run the witness pinned to one CPU and to four CPUs and compare the retained selected exports across both counts and against the Rust export at each count. Reuse the Rust sample fixture and wall verifier, including nominal layer markers, first-layer walls staying unchanged, lower outer at `Z−0.10`, inner at `Z`, upper outer at `Z`, 0.10 mm bead heights and about 0.526 times the matched unedited outer extrusion per distance. For byte controls, slice the exact same project bytes without a session and with a registered but unselected capability and compare complete exports. The plugin exemption in ARD-0112 applies to the selected outputs, which make no OrcaSlicer parity claim.

Deferred: arbitrary models or pass counts, general top-surface eligibility, sloped or curved sub-layer outlines, and new preview behavior.
