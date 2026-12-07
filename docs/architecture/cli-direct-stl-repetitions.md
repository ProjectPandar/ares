# Direct STL repetition admission

Accept a signed `--repetitions COUNT` on the direct STL slice route.
Counts at or below 1 preserve the ordinary slice. For an active count on
this route, return exit 254 and write `result.json` with `return_code` −2
before processing any slice. The report identifies the failure as invalid
parameters at plate index 0.

## OrcaSlicer behavior

`src/libslic3r/PrintConfig.cpp:12940–12944` registers a signed integer
with default 1. The CLI stores the final scalar if the key is repeated.
`src/OrcaSlicer.cpp:4938–4959` skips counts at or below 1, then rejects an
active repetition for slice-all or a one-based selector beyond the
current plate list. A freshly loaded STL has no assigned plate at this
point. Its ordinary placement runs later. The source is OrcaSlicer
v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Ares integration

Register the signed count on `DirectSliceArgs` in
`crates/ares-cli/src/args.rs`. A child module of
`crates/ares-cli/src/direct_stl.rs` owns the direct STL admission decision
and uses the existing invalid-parameters report path. Run the check on a
loaded STL before the normal slice and placement paths. Saved 3MF
repetition and arrangement remain deferred to their own slice, which can
reuse the signed count parser.

## Parity cases

On a direct STL with loaded presets, compare complete normalized G-code
and reports for explicit 1, zero, a negative count, and omitted count.
Compare exit status, file inventory, and stable report fields for count 2
with `--slice 0` and `--slice 1`. Native emits these failure reports
before the timing fields are initialized. Run both CI reference profiles.
