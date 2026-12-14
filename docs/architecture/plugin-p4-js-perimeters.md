# P4 JavaScript staggered perimeters

The JavaScript sample reproduces the Rust sample on its five-layer Arachne prism. The host projects the existing `Perimeters` callback into JavaScript and translates the result into `HookEdit::ReplacePerimeters`. The public core interface and edit validation stay in `ares-core`. The caller supplies the same geometry and settings required by the Rust sample. [ARD-0112](ard-0112-plugin-host.md#decisions) · [Rust sample](plugin-p3-staggered-perimeters.md)

## Attachment and callback

The existing one-shot CLI JavaScript attachment and Worker `jsGCodePlugin` option accept a declaration with `"step": "perimeters"`. A declaration without `step` retains final G-code behavior. The binary WASM and resident attachments retain their existing contract. Launch the JavaScript callback `perimeters(input, options)` once per core callback in a fresh runner instance. The typed scoped options use the same representation as in `gcodePostProcess`. [Final G-code attachment](plugin-js-meta.md)

`input` contains `object`, `coordinateScale`, and `paths`. Each path exposes callback-local `id`, `layer`, `region`, `role`, nullable `insetIndex`, `z`, `height`, `mm3PerMm` and collection `order`. The callback returns `undefined` or a list of edits with `id` and optional `z`, `height`, `flowMultiplier` and `order`, plus an optional `duplicate` object. This mirrors the full core edit shape: `duplicate` carries optional `z`, `height` and `flowMultiplier` and a required `order`, the zero-based position in the resulting collection including the copy. Only the first subpath requests the entity's order. The staggered sample uses the subset without `height` and `duplicate`; a callback that needs an independent copy, such as the subdivided outer walls sample, sets both.

Cap the encoded input and returned JSON at 1 MiB each. Check JavaScript-safe integer ranges for indices and finite numbers for the projection. Decode edits and copies strictly with the same style as the existing numeric fields: reject unknown fields on both objects, reject invalid types and explicit null values for numeric edits, and check the copy `order` (like the edit `order`) against the JavaScript-safe integer range. The host checks the guest memory ranges. Core validates IDs, dimensions and collection order before export. A malformed edit or guest trap fails the slice before publication.

## Runner feasibility

The scratch runner built from `d28de36f3` with Rust 1.99.0 and Clang 21.1.8 retains `ares_gcode_post_process_v1` and adds `ares_perimeters_v1` using the same four-argument, packed-result calling convention. It shares the current option decoding and fresh QuickJS context and marshals the perimeter payload as JSON. The existing admission and metering code accepted both assets under the ARD-0112 decision 11 runner profile.

| Asset | Current bytes | Scratch bytes | Delta |
| --- | ---: | ---: | ---: |
| Raw | 1,155,575 | 1,157,591 | +2,016 (+0.17%) |
| Gzip 9 | 399,541 | 400,110 | +569 |
| Brotli 11 | 314,489 | 315,054 | +565 |
| Metered | 2,745,950 | 2,751,782 | +5,832 |

The current SHA-256 is `645c8c6ab5e25666f4d8cebb8f68f5296e2d75f090e771e486584af97e63e4ba`. The scratch SHA-256 is `b8d3bb5a153fe91e1bd4872d41ccd88d581f92c2fde44c02257969706e048495`. The metered scratch SHA-256 is `1bc94521f9242088d7bb687c113379b2f504519fa749de92663124fe20603947`. The synthetic perimeter callback used 28,606,539 of 100 million fuel units and 22 memory pages, with identical results at both CPU counts in Wasmtime. The formatted release source rebuilds to SHA-256 `4f491330057e493b4c4e1b4e45631f81a03db048ea23f608df550148e2cdaa52`. Its raw and metered sizes match the scratch build. Its gzip 9 size is 400,115 B (+574 B against the previous release), and its Brotli 11 size is 315,031 B (+542 B). The rebuilt asset passed the same Wasmtime probes with identical fuel and memory use. The implementation checks the runner against the release pin and uses the current runtime caps and metering in both engines.

## Verification

Commit the public export witness before enabling the adapter. With an attached no-op JavaScript hook, a selected slice must export successfully and fail on the difference from the Rust sample. Compare complete outputs on the same selected project with deterministic metadata. Use the existing Rust sample and fixture, including its wall Z, flow, collection order and nominal-layer assertions. Compare the complete unattached exports of identical projects at the tests-only and implementation revisions. Compare an attached, unselected export with its unattached control.

Run the native witness at CPU counts 1 and 4. Exercise the same JavaScript sample and fixture through the CLI and through the public Worker in Chromium and WebKit, with the Rust output and unattached export as controls. Recheck the existing final G-code attachment and runner tests. Compare selected bytes between runtimes and CPU counts. The plugin exemption in ARD-0112 applies to the selected outputs.
