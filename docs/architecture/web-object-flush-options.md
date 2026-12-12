# Object Flush Options

## OrcaSlicer 2.5.0 behavior

- **Where.** The object menu has a "Flush Options" submenu right after "Change filament". [GUI_Factories.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/GUI_Factories.cpp#L2132-L2134)
- **When it is shown** (`append_menu_items_flush_options`). All three must hold:
  - the selection lies in one object (`get_object_idx() >= 0`);
  - the current plate contains the selection's bounding box (`PartPlate::contains`). That is the plate shape's box in X and Y, widened by `BedEpsilon`, with any Z below the bed and up to 1000 mm; Y is open on an infinite-Y belt printer;
  - the current plate's filaments (`PartPlate::get_extruders()`, custom G-code not counted) hold one that differs from the first.

  [GUI_Factories.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/GUI_Factories.cpp#L1195-L1216) · [PartPlate.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/PartPlate.cpp#L5304-L5315) · [PartPlate.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/PartPlate.cpp#L3064-L3245)
- **The items.** Three check items: "Flush into objects' infill", "Flush into this object" and "Flush into objects' support". They set `flush_into_infill`, `flush_into_objects` and `flush_into_support` (`FREQ_SETTINGS_BUNDLE_FFF["Flush options"]`). [GUI_Factories.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/GUI_Factories.cpp#L95) · [GUI_Factories.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/slic3r/GUI/GUI_Factories.cpp#L1218-L1276)
  - An item is enabled only when the edited process preset has `enable_prime_tower` (`can_flush`).
  - Its check mark shows the object's own value, else the edited process preset's value.
  - A click writes the negation of that value into the object's `ModelConfig` (`set_key_value`). It then refreshes the object's settings item (`ObjectSettings::UpdateAndShow`).
  - A click takes no undo snapshot.
- **The slice.** `WipingExtrusions` reads each object's `flush_into_*` to choose what the purge goes into. [ToolOrdering.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/GCode/ToolOrdering.cpp#L3399-L3530)
- **The save.** A save writes the object's keys as `<metadata>` in `Metadata/model_settings.config`, as for every object key. [bbs_3mf.cpp](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Format/bbs_3mf.cpp#L8322-L8325)

## Native first

The fixture is `tests/parity/mm-flush-into-infill-labels/project.3mf`. It is a P1S project with two cubes:

- `cube10.stl` on filament 1;
- `cube10b.stl` on filament 2;
- a prime tower, by-layer sequence.

Its project `flush_into_*` keys are set to their defaults: infill 0, objects 0, support 1. The four variants are:

1. unedited;
2. `flush_into_objects` 1 on `cube10b.stl`;
3. `flush_into_infill` 1 on `cube10.stl`;
4. both.

On those variants, the official and seeded Native CLI:

- **apply the object keys.** With "Flush into this object", the purge goes into `cube10b.stl`, and filament used drops from 6.32 / 5.75 g to 1.39 / 0.00 g;
- **match Ares.** An Ares plater session opens each variant, slices it and saves it. Native on that save equals the session's slice in both lanes. The only differences are the generator line and the four CLI group lines (`OrcaSlicer.cpp:3202-3205`).

Ares already ports the slice (`tool_ordering/collect.rs`, `wiping/source.rs`), the object fields and the save. What is missing is the menu.

## Ares boundary

- **Core query.** `ares_core::PlaterSession::shows_flush_options(object)` ports the "when it is shown" test on the session's current plate.
  - The selection box is the union of every instance's `Selection::get_bounding_box`. `PlateList` gains `PartPlate::contains(bb)`.
  - `PlateList::plate_extruders` gains upstream's `conside_custom_gcode` flag. Its callers keep `true`; the menu passes `false`.
  - The config is the one the plate grouping dialog reads: the imported project's settings, else the session project's.
- **Edit.** The click is the object option edit of the Frequent settings slice: `setObjectOption(object, key, "1" | "0")`. It needs no new core edit, and it writes the key even when the key equals the global value, as `set_key_value` does.
- **WASM / TypeScript.** `PlaterSession.showsFlushOptions(object)`.
- **Web.** The object menu, opened on one whole object, shows "Flush Options" after the filament items when the core query says so. It is a submenu with the three check items.
  - An item is checked from the object's own `flush_into_*`, else from the process tab's value for it (the global read the object settings panel already uses).
  - An item is disabled unless the process tab's `enable_prime_tower` is on.
  - A click closes the menu and sends the negated value. It takes no undo step. The object settings header follows the object's options, as `UpdateAndShow` does.

Deferred:

- **Edited process values for visibility.** The GUI reads the edited presets for the plate's filaments (support and wall filaments, `enable_support`, `raft_layers`, the belt keys). The session reads the loaded config, as the plate grouping dialog does, so a process edit that is not yet sliced does not move the menu's visibility.
- **Part, instance and multi-object selections.** The menu is the object menu's. `get_object_idx()` is negative for a selection across objects.

## Proof

`web/e2e/objectFlushOptions.spec.ts` writes the fixture with the project `flush_into_*` keys at their defaults and an empty `print_compatible_printers`, and opens it on the first-run route. The save names its printer `<name>(input.3mf)` and stores no `inherits_group`, so with the fixture's list Native would look that name up and exit -17 (`OrcaSlicer.cpp:1887-1889`, `2959-2968`). With no list, it accepts the save. At the Frequent settings tip the object menu has no "Flush Options", so every test fails first.

1. **The four variants.** Each variant is made through the menu. The unedited one has no click; instead it reads the three items on `cube10b.stl` as unchecked, unchecked, checked.
   - The saved project holds exactly the clicked keys, each on its own object.
   - The sliced plate equals, whole file, both Native lanes slicing that saved project through the CLI.
   - The only normalization removes lines for keys the save does not hold and the CLI creates empty on load: the four group lines (`withoutCliGroups`, `OrcaSlicer.cpp:3202-3205`) and `print_compatible_printers` (`OrcaSlicer.cpp:1895`).
2. **The global fallback.** On `cube10.stl`, "Flush into objects' support" is checked from the process value (1). A click saves `flush_into_support` 0 on that object, and the item then shows unchecked.
3. **One filament hides it.** With `cube10b.stl` changed to filament 1 the plate uses one filament, and the object menu has no "Flush Options". With two filaments it has.
4. **No prime tower disables it.** With the project's `enable_prime_tower` 0, the three items are shown but disabled.
