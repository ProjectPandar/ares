# Warn when opening a 3MF replaces settings

A project that opens successfully after replacing an embedded setting should tell the user what changed. This is a load warning, not a failed import or a validation error in the resulting settings.

## OrcaSlicer 2.5 reference

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/slic3r/GUI/GUI_App.cpp:969–979,9654–9665` hands opened files to the plater. `Plater::priv::load_files` (`src/slic3r/GUI/Plater.cpp:9104–9108`) passes an enabled `ConfigSubstitutionContext` to `Model::read_from_archive`. After import, it calls `show_substitutions_info` when that context is nonempty (`:9482–9486`). There is a log-only branch for Bambu Studio projects identified at `:9303`.

The file overload of `show_substitutions_info` (`src/slic3r/GUI/GUI.cpp:412–426,457–465`) displays a modal information dialog: the named configuration file was loaded, some values were not recognized, and the user should check the replacements. The table gives each setting key and label, the original value, and its replacement. This is separate from the post-load invalid-values notification (`Plater.cpp:9466–9480`). The preset-package overload and the commented-out startup preset report in `GUI_App.cpp:1060–1068` are not the project-open notification.

## Ares scope

- The core loader records substitutions, but `load_project` and `load_project_for_profiles` return the project without the records. Neither WASM `loadScene` nor `PlaterSession.scene()` currently exports them: both use the scene metadata in `crates/ares-wasm/src/scene.rs`. `PlaterSession.invalidValues()` reports validation of the resulting settings, so a successful reset need not appear there.
- Carry the recorded replacement keys from the shared loader through the project into the existing scene metadata on both 3MF paths. Add optional `substitutedSettings: string[]` to the TypeScript `Scene` and omit it when empty. The worker already passes through scene metadata. Do not reopen the archive, infer substitutions from settings, or expose raw input values just for the hint. Report substitutions recorded during import, not later preset refreshes or edits.
- The app uses `createPlaterSessionWithProfiles` and `plater.scene()` for 3MF, not standalone `loadScene`. In `web/app/src/state/actions.ts::importFile`, add a separate section to `loadWarning` when the scene has replacement keys: “Some 3MF settings were replaced while opening this project:” followed by those keys. Preserve the existing invalid-values section when both apply. Render through the existing dismissible `LoadWarning` alert; a clean import or New Project clears it. The import succeeds and its settings remain editable.
- Ares shows the hint for any successful 3MF load with recorded substitutions. Ares intentionally includes Bambu Studio projects so their users are also told when values were reset. Do not copy Orca's modal or old/new table. No new UI framework, CLI change, or change to reset, validation, or preset rules.

## Browser acceptance

Requires the shared malformed embedded option reset. After approval, add a test-only Playwright commit before any warning implementation. Import a project with a mixed-type `upward_compatible_machine` array and a valid authored `wall_loops = 7` protected by the saved process's dirty settings. Check that the project opens and its settings panel still shows `7`, then require the existing load alert to name `upward_compatible_machine`. The test must first fail at the missing alert, not at import or settings retention. A counterpart with only the bad option replaced by its default must open with the same authored value and no alert. Check that the warning is dismissible and does not carry over to a clean project. Keep the existing public `loadScene` reset regression and verify that the new scene field reports the replaced key there as well.
