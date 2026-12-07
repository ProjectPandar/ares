# Single-filament conversion of older project preset names

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
loads the combined settings of an ordinary FFF 3MF through
`PresetBundle::load_config_model`. In `src/libslic3r/PresetBundle.cpp:6333–6360`,
`load_config_file_config` splits out the single filament's original preset
name and `inherits` column. Before `load_external_preset`, it converts the
original name if `inherits` is empty, or converts the parent name otherwise
(`:6349–6353`). `convert_filament_preset_name` (`:6143–6155`) uses the
project's saved printer name to look up the pre-split H2D filament name in
`filament_preset_convert` (`:5998–6004`). An unmatched machine or filament
name is unchanged. Exact and renamed system preset lookup, and the use of a
resolved parent as the refresh base, happen afterward (`Preset.cpp:3044–3069`).

## Ares boundary

Port that pre-lookup step in `crates/ares-core/src/profiles/project_selection.rs`
for slot one of a single-filament `Always` open. Reuse the converter and table
in `profiles/project_selection/external.rs`, which already implement the same
rule for multiple filaments. Use the raw project's `printer_settings_id`,
not the name of the selected or edited printer. Convert only the selected
input field and do it before both materialization and selection. Keep the
existing collection lookup, refresh, and project-local fallback unchanged.

This does not change multi-filament selection, positional CLI retained
refresh, or the installation of standalone embedded preset records.

## Verification

Use the pinned Native preset-selection observer with synthetic 3MF project
settings and a catalog that installs the current system filament without the
pre-split alias. For each witness, supply the corresponding modern spelling
as a control. Verify that Native selects the current system preset and that
its complete selected and edited configurations match the modern control.
Apply the same whole-configuration comparison to Ares through public Always
project settings, keeping the selected identity and system status observable.

- A single filament names the pre-split preset, with an empty parent.
- A single filament names an unavailable child with a pre-split parent.
- An ordinary `renamed_from` parent still works without the conversion table.
- The legacy original already works in a multi-filament project.
