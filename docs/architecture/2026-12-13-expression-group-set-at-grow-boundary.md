# Expression-group set_at grow boundary

Slice: `w3/header-expression-group-grow`. Destination boundary:
`crates/ares-core/src/profiles/project_refresh/filament/slot.rs`, the
expression-group arm of the per-filament slot application. This is a
source-cited port of one upstream block, not a new Ares-owned mechanism.

## Upstream behavior included

- `OrcaSlicer.cpp:3716-3729` (v2.5.0 `40ecc66f78`): in the CLI
  filament-settings block, each loaded filament's scalar
  `compatible_printers_condition` / `compatible_prints_condition` is written
  into `compatible_machine_expression_group` (index `filament_index`,
  group resized to `filament_count + 2` when empty) /
  `compatible_process_expression_group` (index `filament_index - 1`, resized
  to `filament_count` when empty).
- `Config.hpp:450-458`: `ConfigOptionVector::set_at` asserts the vector is
  non-empty, grows it to `i + 1` copying the first entry when the slot index
  is out of range, then assigns. A stored short group therefore ends up
  length `filament_count` (process) with every slot overwritten by its
  preset's condition.
- Dump visibility: `GCode.cpp:8272` `append_full_config` serializes the full
  config (`:8378`); `ConfigOptionStrings::serialize` joins entries with `;`
  and quotes a single empty string (`Config.cpp:99-116`), so length 1 dumps
  `= ""` and length 2 dumps `= ;`.

## Empty-group reachability at the grow point

The grow copies `values[0]`, exactly like upstream `front()`; no fallback
value is invented. This is safe at the Ares call site:

- `slot::apply` runs only for a present filament config, and the caller
  returns early when every filament config is absent, so
  `filament_count >= 1` and every slot index is `< filament_count`.
- When the stored group is missing, `= ` (empty text), or an empty list, the
  group's vector is empty and the existing resize to `length`
  (`filament_count` or `filament_count + 2`, both ≥ 1) makes it non-empty
  before the grow. When it is stored short but non-empty, `values[0]` is the
  stored first entry that upstream copies.
- The remaining upstream case — `set_at` on a genuinely empty vector whose
  resize above was skipped — cannot occur here because the resize precedes
  it with `length >= 1`. Upstream's `assert(!values.empty())` UB is not
  ported; nothing at this boundary can produce it.

## Behavior deferred

- The kept-singular guard stays: when the singular condition key is in the
  project (or protected), the stored group is not rewritten per slot.
- `inherits_group` / `different_settings_to_system` load sizing already
  matches upstream in probes; untouched.
- The `PrintApply` variant gather (`PrintConfig.cpp:11836-11855` over
  `filament_options_with_variant`), both `set_num_filaments` mechanisms
  (`PrintConfig.cpp:10654`, `PresetBundle.cpp:4328`), and the save-path
  group composers (`PresetBundle.cpp:194`, `:392-393`) are separate upstream
  boundaries, out of scope.

## Witnesses (installed-layout CLI slice, Native vs Ares byte comparison)

Input is the Native-resaved two-slot base
`tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf` plus a single
targeted in-test edit of the stored group key:

- P1 stored `[""]`, two slots, by layer: both dump the recomputed
  two-entry group (`= ;`); Ares previously faulted indexing slot 1 of the
  length-1 stored vector.
- P2 stored `["COND"]`: Native discards the stored entry and recomputes
  from the presets; Ares must do the same.
- P4 control: stored `[""]` plus singular `compatible_prints_condition` in
  the project: both keep the stored group (`= ""`), unchanged.
