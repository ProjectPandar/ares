# Prepare object Frequent settings

## OrcaSlicer 2.5.0 behavior

- **The object tab and its Frequent page.** The Objects mode of the process panel shows the selected model object's tab. That tab is `TabPrintObject`, whose keys are the `PrintObjectConfig` and `PrintRegionConfig` keys that are also print options. Its first page, Frequent, lists `layer_height`, `sparse_infill_density`, `wall_loops` and `enable_support`, in that order. [ParamsPanel.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/ParamsPanel.cpp#L288) · [Tab.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Tab.cpp#L3761-L3782) · [Tab.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Tab.cpp#L4309-L4310)
- **A field shows the effective value.** The tab starts from the global process config and applies the object's own keys on top (`update_model_config`). [Tab.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Tab.cpp#L3823-L3925)
- **Editing a field** (`on_value_change`):
  - takes the snapshot `Change Option <key>`;
  - copies the field's value into the object's `ModelConfig` (`apply_only`). The key is always written, even when the value equals the global one.
  - The back-to-system arrow erases the key instead, so the object inherits the global value again.

  [Tab.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Tab.cpp#L3977-L4055)
- **Reset** (`reset_model_config`) is reached from the object list's editing column. It takes the snapshot `Reset Options` and erases every key of the tab from the object's config. [Tab.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Tab.cpp#L3927-L3940) · [GUI_ObjectList.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/GUI_ObjectList.cpp#L6829-L6836)
- **Saving.** A save writes each key of the object config as `<metadata key=... value=.../>` under the object in `Metadata/model_settings.config`, serialized by `opt_serialize`. [bbs_3mf.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Format/bbs_3mf.cpp#L8322-L8325)

## Native first

The fixture is the synthetic two-object `tests/parity/prepare-object-support/two-overhangs.3mf`: an X1C project with layer height 0.2, 15% sparse infill and 2 walls. Overrides go on "Support target" only, as object metadata: `wall_loops` 4, `sparse_infill_density` 40%, `layer_height` 0.12, and all three together. On those projects, the official and seeded Native CLI (`--slice 1`):

- applies every override; each output differs from the unedited project;
- gives identical output in the two lanes.

On the same projects, the Ares CLI and the browser (open, then slice) already equal Native in both lanes. The load, the slice and the save need no change. What is missing is the edit.

## Ares boundary

- **Core edit.** `ares_core::PlaterSession::set_object_option(object, key, value)` ports `on_value_change` for one object.
  - `Some(text)` parses the text into the object's typed `ObjectOptionOverrides` or `RegionOptionOverrides`. A key that neither one owns is rejected.
  - `None` erases the key: the back-to-system arrow.
  - The project object records the edited keys. The save writes them over the loaded object metadata, and the slice replays them onto the loaded input through `PlaterEdits`.
- **Core reset.** `reset_object_options(object)` ports `reset_model_config`: it erases every key of the object tab the object holds.
- **Enable support (scope change).** The existing Enable support edit is the same `on_value_change` on the Frequent page's last field, so it moves onto the generic edit. [Tab.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Tab.cpp#L3781) · [Tab.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/Tab.cpp#L4009-L4034)
  - `set_object_support(object, enabled)` becomes `set_object_option(object, "enable_support", "1" | "0" | None)`.
  - `PlaterEdits::object_support`, a map of each object's Enable support value, is replaced by `PlaterEdits::object_config`: each object's recorded edits, set or erased by key. The slice replays them in place of the Enable support map.
  - The Enable support behavior stays byte-identical: the control, its reset, its undo step, the saved `enable_support` metadata and its place after the other keys, and the slice. `web/e2e/objectSupport.spec.ts` stays unchanged as its regression test.
- **State for the UI.** The object's own options (its object metadata keys, edits applied) reach the Web through the plater layout and the scene.
- **WASM.** The bindings expose the edit, the reset and the options. The Web does no config logic: it commits a field's text with the existing field commit and sends it as-is.
- **Web.**
  - With "Object process settings" pressed and one whole object selected, the Process section shows the Frequent page: Layer height, Sparse infill density and Wall loops as option fields, above the existing Enable support control.
  - A field shows the object's own value, or else the global value.
  - An edited field has the existing revert button (`Revert <key>`), which erases the key.
  - "Reset Options" erases every object option.
  - Each edit is one undo step named as Orca's snapshot, and invalidates the slices.

Deferred:

- the object tab's other pages and keys;
- part settings (`TabPrintPart`) and height-range settings (`TabPrintLayer`);
- editing several selected objects (`m_null_keys`);
- Copy/Paste Process Settings;
- the order of the saved metadata keys: Orca sorts them, while the export keeps its loaded order and appends the edits.

## Proof

`web/e2e/objectFrequentSettings.spec.ts` opens the fixture on the first-run route and selects "Support target". It is failing first on the tree before the edit, where the fields do not exist.

1. **One test per field.** Set `layer_height` 0.12, `sparse_infill_density` 40% or `wall_loops` 4 on "Support target".
   - The saved project holds that key on "Support target" only; "Support control" stays inherited.
   - The sliced plate equals, whole file, both Native lanes slicing the fixture with the same key written into the object's metadata, as `on_value_change` stores it.
2. **All three together.** The same checks hold with all three keys set at once.
3. **Back-to-system and Reset Options.** A field's revert erases its key. Undo brings the key back. Reset Options erases every key, and the plate then equals the unedited fixture's Native slice in both lanes.
4. **Enable support regression.** `web/e2e/objectSupport.spec.ts` passes unchanged on the generic edit.
