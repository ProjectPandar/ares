# Old BBL-family 3MF wrapping-detection force-disable

## Upstream boundary

`OrcaSlicer.cpp:1758-1792` loads the first 3MF with configuration and records
`file_version` from the root model metadata (`bbs_3mf.cpp:1539-1551`: the
`OrcaSlicer` tag takes precedence over the `Application` prefix
`OrcaSlicer-` / `BambuStudio-`). When the first file is a BBL-family 3MF
(`is_bbl_3mf`) and `file_version < Semver(2, 2, 0)`, it sets the local
`remove_wrapping_detect` flag and logs
`old 3mf version %1%, need to set enable_wrapping_detection to false`.

After the embedded configuration, loaded presets, and CLI extra configuration
are merged (`:4168` `m_print_config.apply(m_extra_config, true)`) and validated
(`:4260-4284`), `:4287-4290` applies the flag:

```cpp
if (is_bbl_3mf && remove_wrapping_detect) {
    enable_wrapping_detection_option->value = false;
}
```

The force-disable therefore wins over the embedded value and over a CLI
`--enable-wrapping-detection` override, and runs before validation and
slicing. A BBL-family 3MF at or above 2.2.0 keeps its wrapping detection
setting; a non-BBL 3MF never takes this branch.

## Rust destination

- `crates/ares-core/src/project/preset_version.rs`: Semver ordering helper
  for the parsed normalized version string (4-component `maj.min.patch.xx`
  with optional prerelease/metadata), matching `Semver::operator<` for the
  `< 2.2.0` predicate.
- `crates/ares-core/src/project/domain.rs`:
  `Project::apply_legacy_bbl_wrapping_disable` checks
  `documents().bbl_family_3mf` and `documents().preset_file_version`, then
  sets the typed `enable_wrapping_detection` to false and the raw
  `enable_wrapping_detection` token to `"0"` (so the applied-config footer
  and later re-resolution agree).
- Call sites after every settings resolution that can feed the CLI:
  `project/load.rs` (`load_project_from_archive`, after
  `settings::resolve`), `Project::set_embedded_settings`
  (`profile_project.rs` `into_direct_project`/`into_profile_project`),
  `store_bound_project_config` (`project/domain/preset_refresh.rs`), and
  `with_3mf_profiles` (`project/domain/profile_input/three_mf.rs`).

## Included / deferred

Included: the `file_version < 2.2.0` BBL-family force-disable on the loaded
project settings (saved 3MF and positional saved 3MF routes).

Deferred (separate rows, not part of this slice): the older
`file_version < 1.5.9` translation (`translate_old`), the `< 1.5.9`
thumbnail regeneration, and the `< 1.5.9` feature-filament migration.

## Verification

Both-lane parity test
`crates/ares-cli/tests/orca_parity/cli_bbl_old_wrapping.rs`:

- `old.3mf` (BBL-family `Application` `BambuStudio-02.00.00.00`, wrapping
  detection enabled with an exclusion area over the model): Native slices
  with `return_code 0` and footer `enable_wrapping_detection = 0`; Ares must
  match exit, streams, report bytes, inventory, and generator-normalized
  G-code.
- `new.3mf` (control, `BambuStudio-02.08.01.55` plus `OrcaSlicer 2.5.0`):
  both lanes reject with `-64` and
  `Prime tower is too close to the clumping detection area, and collisions
  will be caused.` (or the object clumping diagnostic), proving the version
  gate rather than a blanket disable.
