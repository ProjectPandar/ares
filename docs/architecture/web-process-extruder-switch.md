# Web process extruder switch

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) lets the Process tab of a printer with several nozzle variants edit each nozzle's slot of the per-variant process options.

## Upstream

- **Switch widgets.** `src/slic3r/GUI/Tab.cpp:560–605` adds the extruder switch (`MultiSwitchButton`) above the pages of the print and printer tabs. The `multi_extruder` icon sits to its left and the sync button to its right.
- **Activation.** `Tab::update_extruder_variants` (`Tab.cpp:8937–8986`) enables the print tab switch when the printer has at least two extruders and `PresetBundle::support_different_extruders` is true. That holds when the `extruder_variant_list` entries of the `nozzle_diameter` extruders name more than one distinct variant (`PrintConfig.cpp:10807–10828`). The selection stays where it was and starts on the first tag.
- **Tags.** `Tab::generate_extruder_options` (`Tab.cpp:9032–9097`) names one tag per extruder, and two for a Hybrid extruder (Standard and High Flow):
  - The extruder name is a toolhead short name on a Bambu printer with two extruders, else `T<n>`.
  - The tag appends the volume type's short name (`short_nozzle_volume_name`, `Tab.cpp:9007–9030`: SF, HF, TPU HF, E3D HF, XHF).
  - The toolhead name for extruder 0 is the deputy toolhead's, and for extruder 1 the main toolhead's. `DevPrinterConfigUtil::get_toolhead_display_name` (`DevConfigUtil.cpp:379–435`) reads them from the model's `resources/printers/<model_id>.json` `tool_head_display_names`, else falls back to Left and Right. It returns the first word for a short name. Of the shipped models, only the X2D (`N6.json:99–110`: Main, Auxiliary) differs from that fallback.
- **Selection to extruder.** `Tab::parse_extruder_selection` (`Tab.cpp:683–716`) maps a tag back to its extruder and volume type.
- **Slot binding.** `Tab::switch_excluder` (`Tab.cpp:9279–9363`) binds every `Option` built with an explicit index to the slot `DynamicPrintConfig::get_index_for_extruder(extruder + 1, "print_extruder_id", extruder_type, volume_type, "print_extruder_variant")` returns (`PrintConfig.cpp:10830–10900`). Hybrid is looked up as Standard. In `TabPrint::build` (`Tab.cpp:3011–3545`), the indexed options are `top_solid_infill_flow_ratio` and the speed, acceleration and jerk options built with `, 0`, including the overhang and bridge speed lines. A tag without a matching slot leaves the binding unchanged.
- **Visibility.** `Tab::update_variant_sizer_visibility` (`Tab.cpp:9264–9277`) shows the switch row only on pages holding a bound option.
- **Sync.** `Tab::sync_excluder` (`Tab.cpp:9365–…`) copies the active slot's edits to the other extruder after a confirmation table.

## Rust and web boundary

`crates/ares-core/src/plater/extruder_switch.rs` ports activation, tags, the initial selection and each tag's slot. It reuses `get_index_for_extruder` and `canonical_variant` from `options/project_variants/index.rs`. The input is the printer's extruder types and variant list, the project's nozzle volume types, the process's `print_extruder_id` and `print_extruder_variant`, and the model ID with the Bambu vendor flag. The X2D toolhead names are a fixed table in core, cited to `N6.json`. `crates/ares-wasm` exposes the model as `processExtruderSwitch`, which takes these inputs as one typed JSON string, and the worker forwards it.

The web Process tab renders the tags and keeps the selected tag. It passes the selected tag's slot to the rows that have a layout index. `web/scripts/extract-process-layout.mjs` now keeps the explicit `, 0` index of `append_single_option_line` and `get_option` in `TabPrint::build` only, so that the generated layout marks the bound rows. The filament tab's explicit indices bind its variant combo, which the web does not show. A bound row edits one element of its vector option, and the edit stores the whole vector with that slot replaced. The modified marker compares that slot only.

## Included behavior

- On a printer whose process switch is active, the Process tab shows the tags above the pages that have bound rows, and starts on the first tag.
- Selecting a tag shows and edits that tag's slot of every bound row. Other slots keep their values in Save Project and slicing.
- A printer without different variants (for example P1S) shows no switch, and its bound rows edit slot 0 only.

## Deferred

- The sync button and its confirmation table (`sync_excluder`).
- The modified colour of a tag.
- The `multi_extruder` icon's per-option marking.
- The printer tab's per-extruder switch, which the web shows as Extruder pages.
- Selecting a tag from a sidebar nozzle change (`update_extruder_variants` with an extruder ID).

## Verification

**Native GUI.** On the pinned Native GUI, the stock H2C 0.4 mm cube project showed `Left SF | Right SF` with Left selected. Its `print_extruder_variant` is Direct Drive Standard, High Flow, E3D High Flow, Standard, High Flow, and its `print_extruder_id` is 1, 1, 1, 2, 2. In Advanced mode the Speed page showed First layer 50 on both tags. Setting it to 55 on Right SF left Left SF at 50. Save Project changed only `initial_layer_speed` slot 3, to `50,50,50,55,50`. The stock P1S 0.4 mm cube project, whose process has the variants Direct Drive Standard and High Flow for one extruder, showed no switch on Quality or Speed. Setting First layer to 55 saved `initial_layer_speed` as `55,50`.

**Browser.** Desktop Playwright repeats that edit through Save Project, and checks that the P1S Process tab has no switch.

**G-code.** The browser opens the H2C 0.4 mm project `tests/parity/h2c-startup-hotend.3mf` and sets First layer 55 on Right SF. Its slice is compared as whole normalized G-code with the official and seeded plater oracles (`web/e2e/platerOracle.ts`). They slice the GUI project that the preset-select probe produces when it opens the same file with the BBL presets installed and edits `initial_layer_speed` slot 3. That project saves the same two changes as the Native GUI above. The Native GUI itself cannot export G-code under the headless display. Before the edit, the browser slice of that project already equals both oracles.
