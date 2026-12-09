# Synchronize AMS filament trays into a preset bundle

Port the data-in/data-out portion of OrcaSlicer v2.5.0's `PresetBundle::sync_ams_list`
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Given a loaded preset catalog, current
project slot state, and a tray snapshot, return the next slot state and configuration changes.
Do not discover devices, select a printer, or mutate the caller's session. This is tray-to-preset
synchronization, not the project `filament_map` nozzle-assignment algorithm.

## Upstream seam

`PresetBundle.cpp`, `Preset.hpp`, `Preset.cpp`, `libslic3r.h`, `PrintConfig.hpp` and `utils.cpp`
below are under `src/libslic3r/`. `Plater.cpp` is under `src/slic3r/GUI/`.

| Source | Included behavior |
| --- | --- |
| `PresetBundle.hpp:50–76,461–465,519`; `PresetBundle.cpp:4569–4716` | Ordered tray snapshot, optional mapping, tray preparation and matching, unknown records, zero-result early return. |
| `Plater.cpp:6097–6165,6387–6394` | Data contract only: tray fields, numeric keys for AMS and external trays, optional `filament_changed`. Neither builder nor change detection is ported. |
| `PresetBundle.cpp:4722–4776,5052–5078` | Snapshot virtual mixed slots by flag and shrink the palette by their count before tray updates; re-append the snapshots afterward. |
| `PresetBundle.cpp:4781–4786,4788–4851,4852–4971,4972–5042` | Retain compatible same-filament user overrides; colour-only, mapped, and direct overwrite/placeholder merge branches. Compute same-tray groups without applying them. |
| `PresetBundle.cpp:4940–4963`; `libslic3r.h:75` | Cap mapped append at `MAXIMUM_AMS_SYNC_FILAMENT_NUMBER = 16`; this is not an input cap. |
| `PresetBundle.cpp:4969–4970,5028–5040,5043–5050,5069`; `PrintConfig.hpp:620` | Project map resizes (`1` and standard volume `0`), support selector resets, mixed-slot map insertion. |
| `PresetBundle.cpp:5080–5113,5400–5424,8598–8671` | Write space-separated multi-colours; finish with Native's minimum preset count and structural flush-layout resize. Not GUI flush-volume recalculation. |
| `PresetBundle.cpp:5162–5177,5356–5364`; `Plater.cpp:6467–6474` | Group the source trays by key for multiple extruders and report which selected system presets to mark visible and installed after a nonzero preset-and-colour sync. No `AppConfig` persistence. |

## Ares destination and public interface

Put the implementation in `crates/ares-core/src/profiles/ams_sync/` on `PresetCatalogHandle`
(`profiles/catalog.rs:124–133`, exported by `profiles/mod.rs:33–37` and `lib.rs:117–129`). Reuse
these existing pieces (paths below are relative to `crates/ares-core/src/`):

- `profiles/catalog/printer_models.rs:45–99` already ports `get_similar_printer_preset`;
  AMS sync takes the resolved printer name, not a printer model or nozzle request.
- `profiles/catalog/chain.rs:61–79,117–155` supplies selectable records, ownership and
  inheritance. `profiles/project_selection/collection.rs:16–27,62–139,344–378` already loads
  stored filament configs and inherited IDs; `profiles/inheritance.rs:339–355` also resolves
  an inherited filament ID through the fragment path. Reuse the catalog/preset resolution,
  not a separate tray-ID catalog. The project selection records are alphabetical and do not
  carry Native's compatibility flag. Construct the AMS candidate view with the ordering and
  effective compatibility below, without changing other collection consumers.
- `profiles/compatible.rs:73–123` and `profiles/compatible/checks.rs:167–254` already evaluate
  printer and print compatibility; reuse those checks for the active printer/process. This is
  not `select_compatible_filaments` (`profiles/compatible/selection.rs:26–113`), which scores
  replacement presets for a printer change, nor `load_installed_filaments` seeding
  (`profiles/compatible/installed.rs:16–61`). Neither score-based replacement nor an
  installed-only filter may change AMS matching.
- `profiles/filament_slots.rs:3–17,75–129` provides slot/project transport and flush-layout
  resize. Reuse the ordinary resize behavior where equivalent; its up-front square-matrix
  and even-vector requirements are too strict for this seam. Do not use `normalize`
  (`:36–73`), which also pads colour vectors for a different caller. Keep other callers'
  validation unchanged. `profiles/catalog/filament_slots.rs:14–53` resolves nozzle and
  minimum counts; its `first_visible_filament` (`:5–12`) is a shortcut and must not stand in
  for Native's visibility-aware fallback. The mixed options are registered in
  `options/registry/definitions/table/pre_middle_filament.rs:45–62`; their exact values and
  presence belong in this operation's state. `options/project_settings.rs:8–15` separates
  project and process options; `project/raw_settings.rs:24` is private, not a wire type.

Proposed entry: `PresetCatalogHandle::sync_ams_list(&self, request: &AmsSyncRequest) ->
Result<AmsSyncResult, SliceError>`. Re-export the request, state and result types from
`ares_core`. No global loaded-bundle state, mutation, storage, or I/O. Use the existing loaded
catalog printer and process by name for this slice; taking unsaved/project-local printer and
process overrides as compatibility inputs is separate work.

| Type | Fields and invariants |
| --- | --- |
| `AmsSyncRequest` | `printer` and `process` preset names, installed filament names (for the system visibility snapshot), `state: AmsSyncState`, `trays: BTreeMap<i32, AmsTray>`, and `mode: AmsSyncMode`. Native `int` keys are iterated in signed numeric order, never in JSON property or input order. |
| `AmsTray` | Strings `filament_id`, `tag_uid`, `ams_id`, `slot_id`, `filament_type`, `tray_name`, `filament_colour`, `filament_colour_type`; `filament_multi_colour: Vec<String>`; booleans `filament_exist`, `filament_slot_placeholder`, `filament_is_support`; optional `filament_changed` (omitted means true). Keep the builder's metadata even when sync does not read it. Empty `filament_id`, not `filament_exist`, determines whether a tray is loaded. |
| `AmsSyncMode` | `Overwrite` (automatically uses merge if any tray is a placeholder); `Mapped { mapping, append_unmapped }`; `ColourOnly { mapping: Option<_> }`. Mapping is a `BTreeMap<i32, AmsTrayRef>` keyed by zero-based project slot indices, with values `(ams_id, slot_id)`, not tray keys or physical extruder indices. Retain signed entries that do not identify a project slot for Native map and merge-hint behavior. |
| `AmsSyncState` | Existing `FilamentSlotState` for preset names and project slot vectors; the edited process's `support_filament` and `support_interface_filament` integer selectors; optional vectors for `filament_is_mixed`, `filament_mixed_components`, `filament_mixed_sublayer_ratios`, `filament_mixed_gradient`, `filament_mixed_gradient_range`, `filament_mixed_gradient_curve`, and `filament_mixed_gradient_per_part`. Do not materialize an absent mixed option. Config outside this projection is not modified. |
| `AmsSyncResult` | Next `state`, `sync_count` (Native return value, not the number changed), returned mapping if supplied, ordered unknown-tray notices, same-tray slot groups, per-extruder tray keys, and the set of `system_filaments_to_install`. Each notice has the tray key and a code for the corresponding Native message. Keeping the prior preset with `has_type` true shares the incompatible-generic message (`PresetBundle.cpp:4688–4689,4703–4707`). Resolve UI labels from the original snapshot; do not return localized strings or pointers. |

For multiple nozzles, grouping returns one vector per nozzle: key bit `0x10000` goes in index
1 (right/main), other keys in index 0 (left); later groups are empty. With one nozzle it returns
no groups. A physical tray key is `ams * 4 + slot`, plus that bit on the right/main side.
External tray keys use the external ID (254 or 255), with the same first/right bit convention.
Grouping is informational; sync still walks the entire ordered map. Mapped lookup selects the
first ordered tray with the matching string pair, not a match on the extruder bit.

Use the catalog WASM adapter (`crates/ares-wasm/src/profiles/catalog.rs:159–172`,
`crates/ares-wasm/src/profiles/catalog/methods.rs:76–87`) as the precedent: `PresetCatalog.syncAmsList(requestJson)`
decodes the typed request, delegates once to core, and serializes the result or returns the
existing `JsValue` error form. Expose a typed async `syncAmsList(request)` on the JS catalog
handle (`web/packages/ares-wasm-js/src/presetCatalog.ts:192–221`), forwarded by the catalog worker
(`workerCatalog.ts:97–115`); use a tagged `mode` and snake_case fields in the serialized
payload. Neither adapter writes state nor reimplements matching. No app UI, device connection,
or new WASM instance is needed.

## Behavior and edge cases

1. **Prepare and match** (`PresetBundle.cpp:4591–4716,4781–4786`). Walk numeric keys. For an
   unchanged loaded tray with a prior preset at its prepared index, keep that preset and take
   the tray's colour fields. Otherwise choose the first compatible same-ID base (a system preset
   or a user root can be its own base; an inheriting user preset is not). Then try the first
   compatible system name starting with `Generic <type>`, and then the longest case-insensitive
   whole-word type match among compatible system `Generic ` candidates. Ties keep the first.
   If no type match, keep the old selection at the prepared index; if absent, try the first
   compatible system generic and then the first compatible system preset. If neither exists,
   skip the tray; don't invent a preset or a notice. Native scans before stripping mixed slots.
   Use Native's generic-first, then name order, excluding built-in defaults for candidate
   iteration (`Preset.hpp:582–591,1022–1041`; `Preset.cpp:3815–3824`); installed visibility
   does not filter that scan. The duplicate-ID log (`PresetBundle.cpp:4498–4515`) does not
   change the winner. `has_type` tests type equality even on incompatible presets; the generic
   diagnostic tests Native's prefix after the fallback (including its empty-type case). A
   compatible non-system current preset survives a slot replacement only if it shares the
   picked preset's nonempty ID; use Native name/rename lookup (`Preset.cpp:3894–3910`).
2. **Empty trays and zero result** (`:4605–4626,4715–4716`). With a mapping, drop references to
   the empty pair and stage `Generic PLA`, `#CECECE`, colour type `"1"`, and existing nonempty
   multi-colours or a singleton grey. This is preparation, not a promise to install or append a
   grey slot. Preserve the returned map behavior, including empty entries inserted by `maps[j]`
   during the descending, size-based scan of sparse maps. Without a mapping, stage empty
   placeholders for alignment and drop ordinary empty trays. If no preset entries were staged,
   return count zero with unchanged project/print state and no install request. Clearing the
   C++ private transient multi-colour scratch list has no public state equivalent.
3. **Overwrite or placeholder merge** (`:4972–5050`). No placeholders: replace the physical
   palette in prepared order, dropping skipped trays, with the same-ID user-retention rule.
   Any placeholder: use the greater of prepared tray count and current physical count. Loaded
   positions replace; empty positions and the tail keep existing preset, colour and type but
   use singleton multi-colour. New empty positions use the first compatible system generic or
   Native `first_visible()` (`Preset.cpp:3935–3959`, including the visible library/PLA preference),
   grey and type `"1"`. Preserve the prefix of both project maps when resizing; new values are
   `1` and `0`. Reset each out-of-range 1-based support selector to `0` against the physical
   colour-type count, before mixed re-append and minimum-count padding. Do not do this in
   mapped or colour-only sync.
4. **Mapped preset-and-colour sync** (`:4852–4971`). Use the pruned map to update existing slots in place.
   Unmapped/missing references keep preset, primary colour and colour type; their multi-colour
   list starts from their primary colour, not the stored list. Return groups of multiple slots
   mapped to the same nonempty pair without deleting any slots. If append is enabled, walk
   unused loaded trays in order; skip equal preset/primary-colour pairs, including a retained
   compatible user override for that ID. The append limit is 16 physical slots; do not
   truncate the original palette or skip mapped updates. Native's append staging does not
   copy the tray's colour type into `AmsInfo`; the appended type is the empty string. Resize
   both project maps to the new physical count. Overwrite and placeholder merge are not capped
   by this append limit, and mixed re-append can put the final count above it.
5. **Colour-only** (`:4788–4851`). Start with the physical primary colours and the stored
   multi-colours, split on spaces as in `utils.cpp:1469–1478`. Use mapped nonempty colours when
   any mapping applied; do not additionally fill unassigned slots by index in that case.
   Otherwise use index order up to the lesser count, skipping blank colours. Updated slots use
   the tray multi-colours or singleton primary when absent. Do not select or append physical
   presets, change their colour types or maps, clear support selectors, or emit install/merge
   actions. The shared mixed and finalization steps still run on nonzero sync.
6. **Mixed slots and finalization** (`:4722–4776,5052–5113,8598–8671`). Snapshot flagged
   virtual presets, primary colours, colour types, component/ratio strings and gradient
   flags/strings in original order; fill missing snapshot values as Native does. Shrink by
   snapshot count from the end, not by filtering flagged indexes. Re-append snapshots with
   map `1` and a singleton multi-colour; do not append a volume map entry for them. In
   colour-only the volume map is untouched, and the re-appended `filament_map` entries still
   reset to `1`. Write the multi-colour config in order: zero colours use the slot primary,
   one colour is copied, and several are joined with one space. For FFF, Native then pads
   only the preset-name list to the minimum (one for shared-nozzle, otherwise the configured
   nozzle count), using first-visible lookup for unavailable names if padding. Resize the
   flush layout if needed, preserving old cells by nozzle/slot and initializing added cells
   by Native defaults. Do not recalculate from tray colours or materials. On nonzero
   preset-and-colour sync report each final selected resolvable system name once, even if
   hidden or already installed. User and missing names are not install requests.

### Defined irregular inputs and upstream undefined behavior not ported

The request must reference loaded active printer and process presets. Reject a non-FFF active
printer at the public interface. Native omits the SLA printer default (`PresetBundle.cpp:529–530`),
so the non-FFF printer loader indexes a nonexistent default (`Preset.cpp:4630–4634`).

Keys outside signed 32-bit range or non-integer JSON keys
cannot represent Native's `std::map<int, ...>` (`PresetBundle.hpp:461,519`); negative in-range
keys are representable. Keep their signed ordering and bit-test behavior and do not reject
mapping indexes outside the physical palette (`PresetBundle.cpp:4607–4610,4853–4875,4894–4897,5162–5177`).

**Preserve defined behavior, even when input arrays differ in length.** Native builds raw tray
metadata at `PresetBundle.cpp:4601–4603`, but compacts tray payloads after dropped ordinary
empties (`:4605–4627`) or loaded trays without fallback (`:4692–4701`). Do not re-align compacted
data or reject a drop by itself. Overwrite uses the prepared arrays; colour-only indexes them
with bounds checks (`:4815–4846`). Mapped lookup bounds-checks the prepared index
(`:4894–4905`); loaded append candidates also guard it (`:4907–4914`). If still in bounds,
use the payload at the raw index, even if it belongs to a later tray. A missing index on those
checked paths skips the update/candidate, not the request. Placeholder merge computes its loop
length from prepared and existing preset counts, but reads the raw loaded flag (`:4981–4992`);
use the same indexing and keep any defined shifted result. An entirely empty preparation
returns before any of these branches (`:4715–4716`).

Do not require equal existing preset, colour and colour-type lengths: overwrite replaces those
vectors, colour-only need not index the other two, and mixed snapshots already handle missing
colours/types (`:4750–4752,4763–4766,4788–4851,5030–5040`). Name-only minimum padding can itself
produce unequal lengths. Non-trailing mixed flags are also defined: shrinking by count can keep
a flagged entry in the prefix and drop an unflagged tail entry; then Native appends the mixed
snapshot again (`:4745–4774,5053–5076`). Keep that result, not a corrected palette.

Writing a nonempty multi-colour result over an empty stored `filament_multi_colour` is a
caller error. Native resizes that option without a default (`PresetBundle.cpp:5111–5113`),
which throws in `ConfigOptionVector::resize` (`Config.hpp:688–700`). This does not apply when the
operation returns early or writes zero entries.

Reject the following undefined operations only on paths that would execute them. Return an
error without a partial state. Do not require alignment that the active branch never reads.

| Native operation | Undefined case and fixture that avoids invoking it |
| --- | --- |
| `PresetBundle.cpp:4923–4927` writes prepared arrays for an invalid raw tray without a bounds check | Mapped sync: a successful tray, an unresolved loaded tray that cannot reuse an old preset or find a compatible system fallback, and an empty tray. The empty raw index is beyond the prepared arrays. Test rejection at the Ares interface only; the Native comparison omits the trailing empty and shows the guarded loaded-candidate skip. |
| `:4992–5003` reads a loaded position without a prepared-index check | Placeholder merge: ordinary empty, placeholder, loaded tray, with three existing physical presets. The ordinary empty is dropped, but the existing palette keeps the loop long enough to read beyond prepared length. Test rejection only in Ares; for a Native comparison make the ordinary empty a placeholder to retain its entry. |
| `:4894–4901,4943–4946,5004–5009` access existing parallel vectors | Mapped assignment can overrun existing names/types; mapped append dedup can overrun existing colours if the name comparison matches; placeholder keep can overrun existing colours/types. Exercise the Ares error paths without Native and use neighbouring ragged fixtures whose active accesses are in range. |
| `:8624–8627,8633–8643,8657–8665` inspect or rebuild FFF flush layout | A zero-length multiplier divides by zero when finalizing FFF. If rebuilding, load/unload reads can reach missing entries. Skip Native for undefined fixtures, including growth to two slots with a one-slot old matrix and one flush-vector entry; compare a safe uneven layout separately. The helper's odd-vector double-pop at target zero is unreachable here: FFF finalization first ensures at least one preset (`:5400–5424,8611–8618`). |

For flush layout, use Native's integer `old_matrix.size() / old_nozzle_nums` and square-root
count (`:8624–8627,8645–8658`), even for non-square old layouts. The count derives read strides;
it does not require the input to be a perfect square. If matrix size already matches the new
size, keep it and the flush vector intact. Otherwise follow the pair-wise push/pop sequence
(`:8633–8643`), including a defined odd-length result when the subsequent reads are in range.
No flush validation runs on early return. Unmapped or stale tray references, unknown IDs,
incompatible candidates, and over-limit append are data outcomes.

## Deferred

- Device JSON parsing (`DeviceCore`/`MachineObject`), pull/subscription agents (including
  non-Bambu printer agents), the GUI tray builder and tray-change history.
- `Sidebar::sync_ams_list` dialogs and guards (`Plater.cpp:6309–6545`), selection export and
  `AppConfig` writes, badges, and caller actions on the project model. In particular no
  `on_filament_count_change` (`:6439–6443`), automatic flush-volume recalculation
  (`:6449–6464`), or same-slot merge execution (`:6515–6545`); only the core merge hints.
- `Sidebar::sync_extruder_list` (`Plater.cpp:6169` onward): nozzle/flow/AMS-count/H2C
  handling. No nozzle or machine changes and no automatic filament/nozzle remapping.

## Native oracle and end-to-end tests

Extend the existing `preset-select` observer, not the production CLI or a stub. Its request
entry (`tools/chain-probe/preset-select.patch:1–9`) and runner (`:248–307`) already load a real
`PresetBundle` and synthetic settings headlessly. Add a dedicated optional request action that
loads synthetic printer, process and filament presets, establishes Native selection,
visibility and compatibility, and explicitly seeds the pre-sync slot arrays and edited process
selectors. Run each case with a fresh bundle. Build each `DynamicPrintConfig` from the typed
fixture's fields, assign `filament_ams_list` by numeric key, then call the real
`PresetBundle::sync_ams_list` with the fixture's mode, map and append flag. Capture the return
value, mutated mapping, warning categories from Native's messages (English locale), merge
hints, exact project vectors, and both edited support selectors immediately after the call.
Call `get_extruder_filament_info` and compare groups using unique fixture tray metadata. For
nonzero preset-and-colour sync invoke real `install_slot_filaments` and compare the resulting system
visibility and installed set to applying Ares's install requests to the same initial set. Do
not run the sidebar sync or recreate material matching in the observer.

`tools/chain-probe/preset-select.nix:1–27` can host this action. The current binary has no AMS
request and cannot run the new cases unchanged; the release AppImage and standalone
shortest-path probe also cannot call this interface. Reuse the variant and
`ARES_ORCA_PRESET_SELECT_BIN` (`scripts/ci/restore-oracles.sh:163–164`). The observer action,
rebuild of the patched v2.5.0 derivation, and rollout of the refreshed pinned oracle image
belong to a **separate oracle prerequisite PR**. Follow the content-addressed image publication
and digest-pin procedure in `docs/workflow.md` before opening the Ares port PR; the port must
consume the already-published and pinned observer rather than release it alongside the tests.

For local oracle builds, pin the Nix builder with `ORCA_BUILD_TASKSET` and keep the output
rooted, per [the workflow](../workflow.md). The patch changes the Orca derivation: a cold
build recompiles and relinks Orca and needs the C++ dependency closure, build storage and
cache space. The packaged dependencies can be reused; a warmed source build can iterate on
changed translation units, but the packaged comparison must be rebuilt. No new Nix variant
or printer hardware is required. No build time has been measured for this action.

Register the `ams_sync` grouping module at
`crates/ares-cli/tests/project_preset_selection/ams_sync.rs` from the `project_preset_selection`
integration target (`crates/ares-cli/tests/project_preset_selection.rs`). Use its existing
oracle runner setup in `project_preset_selection/support.rs`. The slicing suite root
`crates/ares-cli/tests/orca_parity.rs` stays untouched. Select the group with
`cargo nextest run -p ares-cli --test project_preset_selection -E 'test(ams_sync::)' --retries 0`.

Generate Native and Ares output from the same synthetic preset and tray data in each run.
Compare exact ordered vectors and strings, vector lengths, numeric values and return count,
grouping, map entries, notices and install effects. Require the observer and its AMS action
for the comparison. Save the case input, Native command and build identity, and both outputs
as per-run artifacts. The cases cover the following regressions.

| Regression to catch | End-to-end cases |
| --- | --- |
| Wrong mode or fallback | Direct replacement shrinks and resets both out-of-range support selectors; placeholder merge keeps existing empties and fills a new one; mapped updates preserve unmapped slots, return same-slot hints without deletion, and append only when requested. Colour-only exercises one usable mapping, no usable mapping, no mapping, and a blank colour. |
| Wrong material or illegal installation | Exact/base and inherited-user retention, mismatched or incompatible user replacement, ambiguous compatible base tie, unchanged tray with prior preset, generic prefix, longest whole-word fallback, unknown/incompatible notice variants, previous/first-generic/first-system/skipped outcomes. Include a hidden system fallback installed by preset-and-colour sync and a user preset that is never installed. |
| Off-by-one or tray alias | All-empty direct no-op, all-placeholder nonzero result, mapped empty before a loaded tray, stale and sparse maps, more than 16 distinct trays, at/above-cap existing palette, dedup by retained user preset and colour, and overwrite beyond the cap. Shuffle fixture insertion order; use both extruder bits, external trays, duplicate string-pair lookup, and the one-nozzle empty grouping. |
| Corrupted vectors | Distinct primary/empty/single/multiple colours, unmapped mapped-mode vs untouched colour-only multi-colours, appended empty colour type, non-default map prefixes, support selector at and above boundary, mixed tail surviving grow/shrink and colour-only with all gradient metadata, and a true toolchanger requiring name-only minimum padding. Compare untouched values too. |
| Rejection or correction of defined Native results | In mapped mode, map an existing slot to a dropped loaded tray between two resolved trays. Its in-range raw index selects the later payload. In placeholder merge, use an ordinary empty, two loaded trays and a placeholder with fewer than four existing presets. The loaded positions read the shifted payload and staged placeholder within bounds. Also compare signed map keys, non-trailing mixed flags, ragged vectors with no out-of-range read, and a non-square old flush matrix with a safe odd vector. Test non-FFF rejection and the empty stored multi-colour error at the Ares interface only. |
| Binding failure | Load the same synthetic catalog via the JS worker, invoke the public WASM path for one mapped and one colour-only case, and compare their JSON results to the same runtime Native output. Check numeric key order and an invalid-shape rejection separately; reject structurally invalid cases in Rust/WASM, never invoke Native on undefined accesses. |

After the oracle prerequisite lands, add the behavior tests first and verify their failures
against the missing Ares operation. Then implement and check those same cases, affected
preset/filament integration tests, workspace static checks, the WASM build and focused browser
checks. Run
paired Official and Seeded v2.5.0 slicing comparisons to confirm no existing behavior regresses;
those comparisons do not replace the direct Native preset-bundle oracle.
