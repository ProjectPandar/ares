# Per-part linear mixed gradients in by-object printing

Port the by-object admission of per-part linear gradients from OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) on Ares `7e8e79b39997d1113577610a46f3deedf96e2b73`. This slice covers one towerless X1 Carbon object with two disjoint, tagged model parts and two distinct physical components. Both physical tools must be registered by ordinary surface roles.

## Region tagging, per-object order, and emission

`PrintApply.cpp:1092–1169,2062–2079` tags eligible per-part model regions without checking print sequence. `GCode.cpp:3622–3649,4640–4663,4715–4716` constructs or reuses per-object ordering during sequential printing. `GCode/ToolOrdering.cpp:479–499,506–550` invokes the same mixed resolver for that ordering. Lines 910–943, 2461–2481 and 2600–2671 collect and segment tagged-volume layers and attach volume run metadata. `GCode.cpp:7817–7847,7850–7853,7945–8022` consumes it in the shared model emitter at the sampled volume heights.

In `crates/ares-core/src/project/region_graph/gradient.rs::supports_per_part`, remove the temporary `ProcessPrintSequence::ByLayer` exclusion and retain the sublayer-enable check. The existing `project/effective_config/candidates.rs::resolve_project_candidates` then passes eligible slots to region tagging, and `project_slice/gcode_emit/tool_ordering/mixed.rs::MixedFilaments::from_config` admits them. `OrderingScope::Object` already feeds the mixed resolver and emits through `MixedSublayerGroup` and the existing filtered model path, including `layers/tool_buckets.rs::append_sublayers`. A gate-only probe matches both Native lanes for the full matrix; no planner, sampler, emitter, or writer change is required. Preserve volume identity, layer-zero selection and volume-local terminal collapse.

By-object `GCode.cpp:3648` installs the writer inventory from `Print::extruders()`. `GCodeWriter.cpp:806–807` assumes an exact tool lookup. The test registers physical filament 1 through the top surface and 2 through the bottom surface instead of trying to reproduce the Native absent-tool assertion or undefined behavior. Multi-object sequencing, tower interactions in by-object mode, support, paint, custom curves, validation and unregistered tools are outside the scope of this parity claim.

## CLI parity

Use one object with disjoint 3 mm and 6 mm model parts, 0.20 mm nominal layers and logical slot 3 mixing components `1,2` over linear range `0.85,0.15`. Cross by-layer/by-object with per-part/object-wide on otherwise identical registered-tool inputs. At nominal Z 0.40 mm, both parts in an object-wide gradient use `0.167586 / 0.0324138` mm on T0/T1. With per-part enabled, the short part uses `0.165 / 0.035` mm and the tall part `0.167586 / 0.0324138` mm. Before the fix, only by-object per-part differs: Ares leaves the slot unresolved and emits both outer walls at 0.20 mm on T2.

Require full ordered G-code parity in official and seeded Native, normalizing only generator metadata. The committed failing-first run must show only the by-object per-part failure. On the fixed tip, verify both lanes, paired broad coverage, raw one-/four-core equality, and raw base/tip equality for the three controls.
