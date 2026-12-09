# Direct-STL `Print::validate` admission

Status: specification only. No production or test code is changed by this
commit. Direct-STL placement and print-volume parity are intentionally out of
scope for this slice.

## Scope and premise

The stock direct-STL `--load-settings` route has a real validation admission
gap. On the clean base `a81b262778da8ff56e0d3d98412350d4f09510d3`, the smallest
witnesses reproduce in both official and seeded Native lanes:

| witness | Native | Ares | Native diagnostic |
|---:|---:|---:|---|
| 0155 | 205 / `-51` | 0 / `0` | `Line width too small` |
| 0035 | 205 / `-51` | 0 / `0` | relative extruder addressing requires `G92 E0` |
| 0295 | 205 / `-51` | 0 / `0` | `G92 E0` incompatible with absolute addressing |

The complete 14-case validation family is eight line-width cases, four
relative-E cases, and two absolute-E cases.

The current Ares loaded-settings source derives one overloaded
`validate_print` value in `crates/ares-core/src/profiles/entry/load_settings.rs:272-309`.
For direct STL it is false because it currently models the embedded-3MF
`post_process` admission phase, but that same value also suppresses the
applied `Print::validate` call. This slice must split these meanings. Do not
make the existing overloaded flag true for STL and do not add a compatibility
alias or legacy shim.

## Exact Native phase boundaries

### Print validation runs for every CLI input type

The authoritative source is the pinned OrcaSlicer v2.5.0 commit
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, in `src/OrcaSlicer.cpp` and
`src/libslic3r/`.

After the input-specific load/composition and `Print::apply`, the common CLI
plate loop sets the BBL identity and calls:

- `OrcaSlicer.cpp:6986`: `print->apply(model, new_print_config)`;
- `OrcaSlicer.cpp:6990-7005`: determine and set `is_BBL_printer`;
- **`OrcaSlicer.cpp:7009`: `auto err = print->validate(&warnings);`**;
- `OrcaSlicer.cpp:7010-7045`: map a validation error to the CLI exit and stop
  before processing/export.

This loop is not 3MF-only: it is reached for direct STL, 3MF, and the other
CLI input forms after their input-specific setup. `Print.cpp:2583-2721`
contains the width/height/bridge checks, and `Print.cpp:2723-2777` contains the
G92 checks. Those are the checks this slice must admit for direct STL.

### Checks that are 3MF-only and must remain separate

The pinned source's embedded `post_process` guard is
`OrcaSlicer.cpp:1800-1809`: under `normative_check`, it reads the imported
3MF config's `post_process` vector and rejects a nonempty vector before
external settings composition. The earlier parenthetical `OrcaSlicer.cpp:1682-1690`
that appears in an existing Ares comment/spec is stale for this pinned
checkout; those lines are the unrelated `clone_objects`/`load_filaments`
argument check. The exact pinned `post_process` owner is `:1800-1809`.

This guard checks embedded 3MF input, not a direct STL's loaded process or
machine JSON. Therefore a direct-STL fixture with a bad `post_process` value
must remain accepted when Native accepts it. The new post-process gate must
continue to be false for direct STL.

### Loaded-config validation is a third, independent boundary

The common CLI also calls `m_print_config.validate(true)` at
`OrcaSlicer.cpp:4277-4283`, after the full FFF config is assembled and before
slicing. This is not `Print::validate`; it emits keyed
`Param values in 3mf/config error` diagnostics. Its upstream option owners in
the pinned source include:

- `PrintConfig.cpp:12415-12416`: `validate(const FullPrintConfig&, bool)`;
- `PrintConfig.cpp:12523-12550`: bridge/internal bridge flow, clearance, and
  filament-flow-ratio positivity checks;
- `PrintConfig.cpp:12584-12615`: loaded-config extrusion-width upper bounds;
- `PrintConfig.cpp:12618` onward: raw option range checks.

Ares' `ProjectSettingsRaw::loaded_range_options` and typed loaded-config
validation are the port of this independent phase. They must have their own
named gate. This slice must not accidentally turn this phase on or off merely
by changing the post-process or applied-Print gate. The upstream policy is settled: the common CLI reaches
`m_print_config.validate(true)` at `OrcaSlicer.cpp:4277` after direct STL has
been loaded and its full config assembled, so direct STL must run the
loaded-config checks represented at `loaded.rs:307`. Preserve the existing
`validate_config` call boundary, pass a separate `validate_loaded_config`
policy to the loaded-config subchecks, and set that policy true for the
direct-STL CLI route. No unrelated loaded-config behavior may be changed in
this slice.

The same policy applies to the direct-STL export-settings route. The adjacent
`export_stl_settings` path in `profiles/entry/load_settings.rs:32-67` is being
extended to call the common loaded-config validation; when that change lands,
its argument must bind to `validate_loaded_config`, not to the embedded
post-process gate. The slice and export routes therefore share the upstream
`:4277` policy while retaining independent applied-Print and post-process
policies. The later landing must rebase and update this split rather than
reintroduce the overloaded flag.

## Required flag split

The implementation must replace the overloaded semantic use with distinct
state, with names that describe the owner rather than retaining a compatibility
alias:

1. **Applied Print gate** (`validate_print` or an unambiguous equivalent):
   controls only `PlateValidation.print` and the call to
   `print::validate::validate_applied_project`. It is true for validated
   direct-STL loaded-settings slices and for existing validated project/profile
   routes. It is false for explicitly pure-processing routes.
2. **Embedded post-process gate** (`validate_post_process`): controls only
   `validated::validate_post_process` and the pre-overlay embedded 3MF check.
   It is true only for the 3MF/assembly input paths that Native checks at
   `OrcaSlicer.cpp:1800-1809`; it is false for direct STL, including STL
   process/machine files containing a `post_process` value.
3. **Loaded-config gate/policy** (`validate_loaded_config` or an equivalent
   clearly scoped parameter): controls only the checks ported from
   `m_print_config.validate(true)` and its `loaded_range_options`/typed
   subchecks. It must not be coupled to the embedded post-process gate or to
   `PlateValidation.print`. Existing `validate_config` remains the call/no-call
   boundary for this phase.

The exact implementation may choose a struct/enum instead of three booleans,
but each consumer must have one owner and one input-format policy. Do not add a
legacy shim that keeps accepting the old overloaded meaning. Do not move
`Print::validate` into config loading: Native calls it after `Print::apply` at
`:7009`.

## Complete `validate_print` consumer inventory (45 source hits)

This is the complete `git grep -w validate_print` inventory over
`crates/ares-core/src`, `crates/ares-wasm/src`, and `crates/ares-cli/src` at
the base. Each hit is listed by line and assigned to its post-split owner.
`N/A` means public API or documentation/plumbing rather than an independent
upstream gate.

| source hit(s) | current role | post-split owner | direct STL? |
|---|---|---|---|
| `ares-core/src/lib.rs:113` | re-exports `validate_print` | public standalone applied/config validation API; no routing gate | API may be called by STL callers; no implicit change |
| `options/validation/loaded.rs:292` | `ProjectSettingsRaw::loaded_range_options(validate_print)` parameter | loaded-config policy; maps to `PrintConfig.cpp:12415+` / CLI `OrcaSlicer.cpp:4277` | independent policy; do not inherit post-process |
| `options/validation/loaded.rs:307` | gates bridge-flow, clearance, and filament-flow-ratio subchecks | loaded-config policy; `PrintConfig.cpp:12523-12550` | **yes**: common CLI `m_print_config.validate(true)` at `OrcaSlicer.cpp:4277` runs for direct STL |
| `options/validation/loaded.rs:333` | `ProjectSettings::validate_loaded_config(..., validate_print)` parameter | loaded-config policy parameter | independent policy |
| `options/validation/loaded.rs:335` | calls `loaded_config_errors` | loaded-config policy plumbing | independent policy |
| `options/validation/loaded.rs:342` | `loaded_config_errors(..., validate_print)` parameter | loaded-config policy parameter | independent policy |
| `options/validation/loaded.rs:344` | passes the flag to `raw.loaded_range_options` | loaded-config policy plumbing | independent policy |
| `plater/slice.rs:21` | `SliceConfig.validate_print` request field | applied Print gate | validated STL/project route: yes; pure processing: no |
| `plater/slice.rs:41` | copies `SliceConfig` into `ProjectSource` | applied Print gate | same policy as caller |
| `plater/slice.rs:65` | profile-slice function parameter | applied Print gate | yes for validated STL/profile route |
| `plater/slice.rs:77` | writes source flag for edited plater profile | applied Print gate | yes when caller requests validated slice |
| `plater/slice.rs:80` | writes profile flag for edited profile | applied Print gate | yes when caller requests validated slice |
| `print/validate.rs:32` | standalone `validate_print` implementation | actual applied/config validation API | N/A; caller decides |
| `profiles/entry.rs:177` | validated CLI profile source sets true | applied Print gate | yes, including direct STL validated profile path |
| `profiles/entry.rs:179` | validated CLI profile input sets true | applied Print gate | yes for direct STL validated profile path |
| `profiles/entry.rs:316` | default profile source false | pure/unvalidated default source | remains false unless validated entry selects it |
| `profiles/entry.rs:352` | default profile input false | pure/unvalidated default source | remains false unless validated entry selects it |
| `profiles/entry.rs:357` | default profile source false | pure/unvalidated default source | remains false unless validated entry selects it |
| `profiles/entry/load_settings.rs:154` | assembly fast path sets true | applied Print gate plus separately derived 3MF post-process policy | assembly/3MF: yes; do not reuse for STL |
| `profiles/entry/load_settings.rs:275` | derives one flag from Assembly or 3MF bytes | currently post-process plus Print gate plus loaded-config policy | split: post-process only 3MF; Print policy based on validated route; loaded-config independent |
| `profiles/entry/load_settings.rs:303` | stores flag in `ProfileInput` | currently post-process/Print overload | store separate post-process and applied-Print policies |
| `profiles/entry/load_settings.rs:308` | stores flag in `ProjectSource` | currently all downstream overload | store separate policies |
| `project_slice.rs:103` | passes source flag into `ProjectInput::load` tuple | currently post-process tuple position | pass only the post-process gate here, with separate config/Print state elsewhere |
| `project_slice/cli_plates.rs:174` | CLI plate source sets true | applied Print gate | yes for validated CLI plate slicing |
| `project_slice/option_stl.rs:189` | option-STL API request parameter | applied Print gate | validated option-STL: yes; pure option processing: no |
| `project_slice/option_stl.rs:194` | forwards flag as `(validate_print, record_moves)` | applied Print gate plumbing | same caller policy |
| `project_slice/option_stl.rs:204` | receives tuple in shared slice function | applied Print gate plumbing | same caller policy |
| `project_slice/option_stl.rs:211` | writes source field | applied Print gate | same caller policy |
| `project_slice/profile_entry.rs:53` | derives `validate_post_process` from source flag | embedded post-process gate | direct STL: no |
| `project_slice/profile_entry.rs:191` | sets `PlateValidation.print` | applied Print gate | direct STL validated profile: yes |
| `project_slice/profile_entry.rs:243` | passes source flag to loaded-config validation | loaded-config policy, not Print gate | independent; do not couple |
| `project_slice/source.rs:15` | `ProjectSource.validate_print` field | rename/split into applied Print policy plus independent fields | direct STL applied policy: yes in this slice |
| `project_slice/source.rs:86` | `ProfileInput.validate_print` field | split applied Print and post-process/profile policy | direct STL applied policy: yes; post-process: no |
| `project_slice/source.rs:294` | bytes-source default false | pure/default source | remains false unless validated caller sets it |
| `project_slice/state.rs:41` | builds `PlateValidation.print` | applied Print gate | direct STL validated loaded-settings: yes |
| `project_slice/state.rs:63` | derives `check_post_process` | embedded post-process gate | direct STL: no |
| `project_slice/state.rs:107` | passes flag to `validate_loaded_config` | loaded-config policy | independent; no accidental coupling |
| `project_slice/streaming.rs:166` | project source sets true | applied Print gate plus separate policies | validated project route: yes |
| `project_slice/streaming.rs:189` | receives public validation parameter | applied Print gate parameter | direct STL/project according to API contract |
| `project_slice/streaming.rs:207` | writes source flag | applied Print gate plumbing | same caller policy |
| `project_slice/validated.rs:14` | documentation says true gates post-process | documentation of embedded post-process gate | must be rewritten to name the new field |
| `project_slice/validated.rs:166` | validated source sets true | applied Print gate; post-process separately derived | input-specific; STL Print yes, post-process no |
| `project_slice/validated.rs:238` | validated source sets true | applied Print gate; post-process separately derived | input-specific; STL Print yes, post-process no |
| `project_slice/validated.rs:321` | validated source sets true | applied Print gate; post-process separately derived | input-specific; STL Print yes, post-process no |
| `ares-wasm/src/plater.rs:267` | WASM plater requests validation | applied Print gate | yes for validated plater slice; no filesystem post-process |

The three `loaded.rs` signatures/calls are plumbing for the same independent
loaded-config phase, not three additional Print calls. Likewise the repeated
source/profile assignments are listed because each must be changed or
explicitly retained during the split; none may silently inherit the 3MF-only
post-process policy.

## Smallest implementation seam

1. Add the separate post-process policy to `ProjectSource`/`ProfileInput` and
   thread it through `ProjectInput::load`/`load_profile_slice`. Replace the
   current `source.validate_print && source.normative_check` condition in
   `state.rs` and the `SelectedProfile.validate_post_process` construction in
   `profile_entry.rs` with that policy. Preserve the pre-overlay embedded 3MF
   check and do not inspect direct-STL loaded process/machine files for this
   guard.
2. Keep the applied Print policy at the `PlateValidation.print` seam. In the
   direct-STL loaded-settings validated path, set only this policy for the
   missing `Print::validate` phase. Do not make the old composite flag true.
3. Give the `validate_loaded_config` argument a name/field that describes the
   independent `PrintConfig::validate` port. Preserve its current call
   boundary and set its direct-STL value true because the common CLI
   `m_print_config.validate(true)` owner runs for direct STL. Apply the same
   policy to the direct-STL export-settings route when its validation call
   lands. This keeps the applied-Print gate from changing loaded-config
   diagnostics; the direct-STL loaded-config policy is set independently from
   its common CLI owner.
4. Keep pure-processing APIs, WASM, plater no-validation calls, and existing
   3MF validated routes behaviorally unchanged except for the explicit split.
   No legacy field alias, fallback interpretation, or compatibility shim is
   permitted.

## Required public checks

Run the official and seeded Native comparisons with the same Ares binary
and separate outputs for each case.

### Validation witnesses and family sweep

- `0155`: Native 205 / Ares 0, exact `Line width too small`.
- `0035`: Native 205 / Ares 0, exact relative-E diagnostic.
- `0295`: Native 205 / Ares 0, exact absolute-E diagnostic.
- All 14 grouped validation cases: eight width, four relative-E, two
  absolute-E; both lanes. Expected after implementation: Native and Ares reject with matching
  exit/result/message and no G-code.

### Controls

1. **Existing STL success:** retain and run
   `crates/ares-cli/tests/orca_parity/direct_stl_auto_arrange.rs::cli_direct_stl_slices_a_cube_with_stock_inherited_presets`
   as the existing direct-STL loaded-settings success control. Its `--arrange
   1` placement is intentional; default placement is outside this slice.
2. **Bad direct-STL post-process:** clone the smallest loaded-settings process
   fixture into a temporary process JSON, add a nonempty `post_process` array
   (including `['']`), and keep machine/filament/model unchanged. First record
   Native's result. If Native accepts, Ares must accept and slice after this
   slice; this proves the new Print gate did not enable the 3MF-only post-process gate.
   If Native rejects for an independent loaded-config reason, preserve that
   exact attribution and do not use the witness as a post-process assertion.
3. **Existing validated 3MF post-process rejection:** retain the existing
   `option_coverage/post_process.rs` coverage to prove a nonempty embedded 3MF
   `post_process` remains rejected before slicing.
4. **Pure-processing controls:** retain existing unvalidated/`no_check` and
   option-only processing controls; no new validation is inferred from a
   successful pure-processing call.

### Comparison outputs

Record Native/Ares argv, exact exit code, result JSON, stderr, G-code absence
for rejects, and relevant config identity. Do not compare only shell status:
Native result `-51`/`-50` maps to CLI shell exits 205/206. Run official and
seeded lanes independently and report any lane divergence before accepting the
slice.

## Non-goals and stop conditions

- No placement, arrangement, rotation, or print-volume changes.
- No external post-process execution.
- No changes to loaded-config option semantics unless a dedicated control
  proves that the split itself changes a Native-owned common CLI phase; stop and
  report such a finding as a separate candidate.
- No broad rename-only churn: every renamed field must be tied to one of the
  three owners above and covered by the consumer inventory.
- If the bad direct-STL `post_process` control is rejected by Native for a
  different phase, stop before implementation and report the exact phase.

## Verification

Reproduce the three validation mismatches on
`a81b262778da8ff56e0d3d98412350d4f09510d3`. The existing post-process and
loaded-config controls must continue to pass.
