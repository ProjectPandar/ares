# Outer brim around belt copies with Snug support

## Native behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/BeltBrim.cpp:403–435` combines translated model-slice obstacles with spacing coverage from the brim owner's installed support fills. Both the coincident band and the apron use half the band height as the support-layer lookup tolerance (`:561–595`). This lookup does not distinguish Grid from Snug. On the two-copy overhang, adding Snug support shortens an outer-brim segment while still printing the support and interface.

## Rust boundary

On `b83fed0fa`, `crates/ares-core/src/project_slice/belt/support_admission.rs::admits_support` already admits unpainted automatic Snug support on its own. The combined gate in `belt.rs:162–168` rejects the same job with active outer brim because `belt/brim/mod.rs::admits_support_brim` does not include automatic Snug. Extend that gate only for by-layer X45 jobs with two placements of one single-part unpainted object, one configured and used filament, positive-width outer-only brim, and no raft, enforced support layers, or active belt purge. Reuse the existing support generation and the owner-local coverage in `belt/brim/bands.rs`; no other placement counts, rotations, support styles, or brim types change. If the admitted job reveals a separate motion or geometry mismatch, stop at that difference rather than widening the change.

## Verification

Slice the same saved two-copy overhang through the CLI in both Native lanes. The Snug-plus-4 mm outer-brim case must show actual support, interface, and a shortened brim extrusion before comparing Ares with Native. Four controls isolate the combination: Snug only, Grid plus outer brim, Grid only, and brim only. The brim-only control prints the corresponding unshortened segment. Compare ordered output using the existing belt parity normalization; do not assert move counts. Before the fix the combined Snug case alone must fail at Ares admission. After the fix compare unchanged control Ares bytes against base, require no broad belt parity regressions or selected skips, and check the focused cases at one and four CPUs.
