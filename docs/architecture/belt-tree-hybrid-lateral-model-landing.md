# Tree Hybrid model landings on lateral belt copies

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) separates
belt instances into individual `PrintObject`s
(`src/libslic3r/PrintApply.cpp:1953–1979`). When plate-only routing is off,
`Support/TreeSupport.cpp:2980–3029` groups nodes that cannot reach the belt
by the model part they can land on. The lower contact search uses the
current print object's own layers (`:2408–2524`). When facets are painted,
`PrintObject.cpp:5494–5519` projects the shared model-volume paint into
that instance; the detector subtracts blockers before appending enforced
overhangs (`Support/TreeSupport.cpp:1174–1178,1254–1260,1275–1282`).

Extend `crates/ares-core/src/project_slice/belt.rs`'s general Hybrid landing
layout to one single-part owner with lateral copies certified by
`belt/support_admission.rs::lateral_copies_frame`. This adds X/+30°
automatic Tree Hybrid model landings for by-layer copies with one
configured and used filament. Preserve the single-placement and
other support-style rules. Then extend the existing lateral Hybrid
predicate in `belt/painted_support.rs` to allow the same model-landing
routing. Use the existing per-instance projection and tree generation;
leave the remaining paint, volume, annotation, brim, raft, and enforced-layer
restrictions intact.

Use two lateral copies of the synthetic slim shelf. Compare unpainted and
mixed-painted model landings with their plate-only variants. With model
landing enabled, Native must print shelf interface on each copy; with
plate-only routing it must not. Keep the mixed-painted single landing and
support-off controls. Run Native before the Ares comparisons in both
reference lanes and compare complete ordered G-code for Native, the CLI,
and the public Rust API after removing only the generator banner.
