# Global legacy extruder propagation in typed normalization

This slice ports OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Source paths below are relative to the upstream `src/` tree.

## Upstream boundary

`DynamicPrintConfig::normalize_fdm` propagates a nonzero legacy `extruder`
option to the six feature filament selectors, overwriting each selector that
is absent or zero (`PrintConfig.cpp:10350-10374`). The same block opens
`normalize_fdm_1` (`PrintConfig.cpp:10428-10452`). `Print::apply` runs the
split form before slicing (`PrintApply.cpp:1365` calls `normalize_fdm_1`),
and the CLI runs the whole form on the composed print config before action
dispatch (`OrcaSlicer.cpp:4226`, with no used-filament count, so only the
extruder, spiral, and resolution blocks act there). Support selectors are
deliberately not propagated to (`PrintConfig.cpp:10366-10372`).

The Rust destination is the typed normalization stage in
`crates/ares-core/src/options/project_fdm_normalization/stage1.rs`, called
through `project_fdm_normalization::normalize_fdm_1` from
`crates/ares-core/src/project/effective_config/phases.rs`. That phase already
reads two raw-map facts that have no typed field — the mixed-filament flags
for `normalize_fdm_2` — from `project_settings_raw`. The global `extruder`
option is the same kind of fact: `ProjectSettings` intentionally has no field
for it (the typed carrier's region fields hold the six selectors, each
defaulting to zero), and adding a field would give a consumed-on-load legacy
key a permanent typed home plus serialization obligations on every typed
round-trip. Instead the phase reads the raw `extruder` token the same way it
reads `filament_is_mixed`, passes the parsed value into stage 1, and stage 1
writes the extruder to each selector that is still zero. Absent or zero raw
`extruder`, and unparsable tokens, leave the selectors untouched, matching
the upstream `has` guard and zero guard. Selector values above zero are
never overwritten.

Included: the six-selector propagation in the typed slice path
(CLI slice, loaded-preset slice, web slice). Deferred: the raw-map export
ports and the JSON `SliceOptions` compatibility methods, which keep their
own representations; per-object extruder handling, which already lives in
the region merge fallback (`PrintObject.cpp:4294` counterpart) and does not
read the global key.

## Witnesses

One synthetic saved project: a cube saved by OrcaSlicer with two filament
slots, edited so the global `extruder` is `2`, five selectors are `0`, one
selector is `2`, and one is `1`. Upstream output prints the five zero
selectors on filament 2, keeps the authored `2` and `1`, and drops the
legacy key, so the cube changes tool once per feature group instead of
alternating tools. The witness slices this project with the OrcaSlicer CLI
and compares the full ordered G-code stream, and slices it through the
public API and CLI entry points against the same stream. A control with
`extruder` absent keeps today's behavior. A spiral-mode variant and the
existing prime-tower and mixed-filament cases run alongside as the
regression cohort for the surrounding stage 1 and stage 2 blocks.

Failure modes: the legacy key dropped without propagation (selectors stay
zero and clamp to the first filament downstream), propagation overwriting
an authored nonzero selector, propagation to support selectors, and
propagation when the key is absent or zero.
