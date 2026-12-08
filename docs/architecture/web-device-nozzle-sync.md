# A signed-in Hub printer selects its installed single-head nozzle

The Devices tab already reads signed-in printer details and the Prepare sidebar already exposes the
same-model nozzle selection. This slice connects those two paths for a Bambu single-head printer:
a user asks to synchronize a device, the web app reads the authenticated tenant detail, extracts one
usable nozzle diameter, and asks the existing preset catalog to resolve and select the matching
printer variant. Rust/WASM remains the owner of preset lookup and selection compatibility; TypeScript
only maps the Hub response and coordinates the existing state APIs.

This is a web reach of the single-head portion of OrcaSlicer's printer-information synchronization.
It does not turn a Hub snapshot into a new preset or reproduce the desktop dialog transaction.

## Upstream owner and qualified Native path

The source boundary is pinned OrcaSlicer v2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`:

- `Sidebar::sync_extruder_list` (`src/slic3r/GUI/Plater.cpp:6169-6307`) obtains the connected
  machine, checks initialization and printer identity, reads the installed nozzle information, and
  applies the result.
- `Sidebar::priv::switch_diameter_to` (`Plater.cpp:1908-1944`) keeps an already matching diameter;
  otherwise it calls `PresetBundle::get_similar_printer_preset({}, diameter)` and selects the preset
  it returns.
- `PresetBundle::get_similar_printer_preset` (`src/libslic3r/PresetBundle.cpp:5322-5354`) resolves
  the same printer model and requested variant. The web catalog method
  `similarPrinterPreset` is the corresponding Ares boundary.
- `TabPrinter::set_extruder_volume_type` (`src/slic3r/GUI/Tab.cpp:8678-8704`) is downstream of
  the full desktop transaction. This slice always uses Standard volume for a single head and does
  not port flow-type selection.

The Native qualification invokes the observer with only the device diameter `0.2`, not an expected
preset name. The observer calls `get_similar_printer_preset`, records the returned name, and then
selects that returned preset. With H2S selected at 0.4 mm, Native returned and selected `Bambu Lab
H2S 0.2 nozzle`, yielding `["0.2"]` and `["Standard"]`. A request that contains the target preset
name is invalid for this witness. The oracle build is the pinned preset-select variant and must be
rooted before use; a missing required oracle is an execution error, not a skip.

## Hub input

The source of truth is the read-only Hub contract
`contracts/hub-client.openapi.json`, `GET /api/v1/tenants/{tenant_id}/printers/{printer_id}`.
The existing list model is intentionally small, so the detail response adds only the fields needed
here:

- `compatibility.normalized_model` identifies the Hub's normalized machine model;
- `compatibility.nozzle_layout` identifies the installed single-head layout;
- `nozzle_temperatures[].diameter_mm` is the reported physical diameter;
- `nozzle_temperatures[].nozzle_type` is observed metadata but is not used in this Standard-only
  slice.

A detail response is usable only when it identifies a Bambu printer, identifies a supported model,
has exactly one nozzle entry, and that entry has a finite positive `diameter_mm`. A missing,
null, non-finite, zero, negative, or ambiguous diameter is an error and leaves the current preset
selection unchanged. Temperature values, array order on a multi-head device, display names, and
inferred defaults are never used as a diameter.

The model passed to the catalog is `normalized_model`, not the Hub display `model`. A response whose
model does not match the currently selected printer's model is rejected before selection. This keeps
the scope to the Native same-model resolver and avoids the desktop mismatch confirmation dialog.

## Web transaction

The Devices card exposes **Sync nozzle** only for a supported Bambu single-head printer. On click it:

1. refuses when there is no signed-in Hub session, no active printer selection, a project with no
   selected printer, an active slice, or an edited project nozzle/filament state that this action
   would overwrite;
2. requests the authenticated tenant printer detail, never relying on the list response or the live
   event snapshot;
3. validates the model and single usable diameter described above;
4. calls the existing `selectPrinterModel(model, current, diameter)` boundary. The catalog resolves
   the matching preset; the caller does not construct or select a preset name;
5. lets the existing selection transaction update compatibility, preserve the current process and
   filament choices, save the selected printer, and invalidate stale slices;
6. shows success only after the selection transaction completes. A failed request or rejected input
   reports an error and does not partially update the selection.

A matching diameter is a no-op: it remains the selected preset and does not change process or
filaments. A different valid diameter selects the same model's matching variant, just as the Native
resolver does. The action is serialized with the existing printer-selection request lifecycle, so a
later user selection or project change wins and an old response cannot overwrite it.

## Included and deferred behavior

Included:

- authenticated detail fetch and typed decoding of the existing Hub fields;
- Bambu single-head model matching;
- valid diameter extraction and same-model `similarPrinterPreset` selection;
- matching-diameter no-op and missing/ambiguous-diameter error controls;
- persistence and slice invalidation through the existing selection machinery;
- Native qualification and a Playwright witness for the user-visible selected preset and effective
  nozzle diameter.

Deferred from `sync_extruder_list` and this slice:

- dual or multi-nozzle layouts, left/right mapping, `physical_extruder_map`, and nozzle counts;
- nozzle flow types, High Flow, Hybrid, TPU, rack/H2C, and any non-Standard volume choice;
- machine initialization, connection-state navigation, and desktop mismatch confirmation dialogs;
- automatic synchronization on connect, background polling, and live event snapshots;
- AMS tray synchronization, already implemented by the separate **Sync AMS** action;
- changing a project-only nozzle override, changing process or filament presets, or recalculating
  flush volumes beyond what the existing selected-printer transaction already does.

## Proof

The Native observer and the web test use the same model and requested diameter. The observer records
both the resolver output and the selected result, so a test cannot pass by embedding the expected
`Bambu Lab H2S 0.2 nozzle` name. The browser witness starts with H2S 0.4, supplies a detail response
reporting 0.2, and checks the Prepare printer preset and Nozzle diameter controls after returning from
Devices. Separate controls report 0.4 and omit `diameter_mm`; the former remains selected and the
latter reports an error without changing the selection. The test also asserts the detail endpoint
returned HTTP 200 and that the list/live snapshot was not used for the sync input.
