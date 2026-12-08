# Web Purge mode

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) exposes **Purge mode** in the Filament sidebar. `src/slic3r/GUI/Tab.cpp:6491–6510` reads the edited printer's `support_fast_purge_mode` and `extruder_max_nozzle_count` and resets a project mode that the new printer cannot use. `Plater.cpp:3309–3325` opens the capability-specific dialog, commits its choice to `project_config` on Confirm, and updates the plater. `PurgeModeDialog.cpp:49–99` reads the current project mode and offers Standard and Fast for a Fast-capable printer. `src/libslic3r/PrintConfig.cpp:8313–8317` defines `prime_volume_mode` as a project enum. Standard is serialized as `Default`.

## Included behavior

- In Prepare, show **Purge mode** when the printer supports Fast or has a non-nil sub-nozzle count greater than one. With Fast support, **Purge Mode Settings** opens with the current choice selected, including with one filament slot. Cancel and Escape discard the pending choice. Confirm applies the choice and invalidates the current slice when the mode changes. On a printer that supports only Prime Saving, the button is visible and disabled until that dialog is available.
- Save Project and the next slice consume the project mode through the existing composition. Loading a printer with neither capability resets the mode to Standard. Loading a printer without multiple sub-nozzles resets Saving to Standard, and loading a printer without Fast support resets Fast to Standard. A compatible mode survives the printer load.

Core applies the visibility and reset rule to the loaded or selected printer configuration. Reuse `ProjectPrimeVolumeMode` in `crates/ares-core/src/options/project_runtime_options/print_source.rs` and the existing `prime_volume_mode` project key in `profiles/project_selection/groups.rs`. The WASM worker returns visibility and effective mode. The sidebar holds the pending choice only while the dialog is open.

Deferred scope covers the Prime Saving dialog, per-object flush destination controls, and new purge planning behavior.

## Verification

On the pinned Native GUI, a stock A2L 0.4 mm project containing `tests/parity/cube10.stl` reopened on Standard after selecting Fast and cancelling. Confirming Fast selected it on the next open. Saving Fast, then confirming Standard and saving again, yielded identical project configuration except for `prime_volume_mode` (`Fast` and `Default`). A separate Native session opened the Fast archive, confirmed its current mode in the dialog, switched to the stock P1S 0.4 mm in the printer combo, and saved `prime_volume_mode = Default` with `support_fast_purge_mode = 0`. The P1S sidebar hid the control.

The stock H2C 0.4 mm printer showed Prime Saving with sub-nozzle counts `1,6`. Confirming it saved `Saving`. Switching to A2L kept the button visible and saved `Default`. Reopening the H2C archive preserved Saving. Switching from the reopened H2C project to P1S hid the button and saved `Default`.

Desktop Playwright exercises Cancel, Confirm, reopen, and the Native-qualified Fast and Saving resets through Save Project. The cube witnesses the projected configuration. Existing slicing tests cover consumption of the mode in multi-filament purge planning.
