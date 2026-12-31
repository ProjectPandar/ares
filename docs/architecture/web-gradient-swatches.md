# Gradient filament swatches

A two-component mixed slot with `filament_mixed_gradient` is drawn as a vertical fade of its
two component colours over Z. This document inventories every place the original draws that
fade and what the web page draws there today. It records the design before the page changes.

## How the original builds and draws a ramp

- `FilamentBitmapUtils.cpp:260-284` (`mixed_gradient_ramp`) returns a ramp only for a mixed
  slot with `filament_mixed_gradient` and exactly two components. The components stay in
  config order; the curve expresses the first component's ratio over Z and therefore decides
  which component is at the top. Its `component_colour` reads `filament_colour[component - 1]`
  and falls back to `#D9D9D9` when the colour is missing or invalid.
- `FilamentBitmapUtils.cpp:235-258` (`mixed_gradient_curve`) uses the custom
  `filament_mixed_gradient_curve` when it parses to at least two anchors, else a straight line
  between `filament_mixed_gradient_range` endpoints (each strictly inside `(0, 1)`), else
  `0.10 -> 0.90`.
- `FilamentBitmapUtils.cpp:215-229` (`sample_gradient_ramp`) takes `steps` samples at
  `t = (i + 0.5) / steps` (or `0.5` for one step) and blends `first`/`second` with weights
  `{r1, 1 - r1}` through `blend_n_colors` (`:198-213`), which calls `blend_color_multi` with
  weights scaled by `10000` and falls back to `(128, 128, 128)` on an invalid result.
- `Plater::get_filament_gradient_ramps` (`Plater.cpp:22048-22080`) caches 64 bands per slot
  against `filament_is_mixed`, `filament_mixed_gradient`, `filament_mixed_components`,
  `filament_colour`, `filament_mixed_gradient_range` and `filament_mixed_gradient_curve`.
  `mixed_gradient_ramp` is the single source for the cached ramps and the direct sidebar and
  publish chips.
- `fill_gradient_ramp_rect` (`FilamentBitmapUtils.cpp:286-298`) paints row 0 at the top with
  the last ramp entry: the ramp is ordered bottom-to-top, so `ramp[0]` is the bottom and the
  last entry is the model's top. `ImGuiWrapper::draw_gradient_ramp`
  (`ImGuiWrapper.cpp:2568-2585`) does the same for ImGui pause bars.
- Label ink is taken from `ramp[ramp.size() / 2]` where a number sits on the fade
  (`Plater.cpp:4556`, `GLCanvas3D.cpp:11709-11710`, `GLGizmoMmuSegmentation.cpp:343-346`).

## Inventory

| Place | Original 2.5.5 | Ours today (`line-0.1.122`) |
| --- | --- | --- |
| Sidebar physical filament row | `PlaterPresetComboBox::update` (`PresetComboBoxes.cpp:1189-1191`) calls `get_extruder_color_icons(true)` (`wxExtensions.cpp:572-603`); a slot with a non-empty ramp uses `create_gradient_ramp_bitmap` (`:666`) and a vertical fade with the last ramp entry on top. For a gradient slot `get_filament_colors_render_info` reports the two endpoint colours and `get_filament_color_render_type` reports `"0"` (`Plater.cpp:21967-22044`), so the icon takes the ramp branch instead of the ordinary multi-colour bitmap. Labels use the icon's own contrast. | `web/app/src/sidebar/FilamentSection.tsx:42,140,149` calls `slotColours` and `swatchStyle` (`web/app/src/state/filamentColours.ts:20-69`). `FilamentSlot.gradientRamp` from the core is carried as `SlotColours.ramp`; `swatchStyle` returns a **vertical** `linear-gradient(to top, ...)` with the middle band's luminance choosing the number ink. Non-gradient physical rows keep the solid or horizontal rules. Mixed rows are skipped at `FilamentSection.tsx:128-130` and shown in the Mixed Filament panel. |
| Mixed Filament panel row | `Sidebar::update_mixed_filament_list` (`Plater.cpp:4346`; swatch at `:4538-4560`) computes `mixed_gradient_ramp(project_config, cfg_idx, swatch_sz)` and swaps in a custom `grad_panel` that paints `fill_gradient_ramp_rect` (`:4550`); number contrast comes from the middle band (`:4556`). Non-gradient rows keep the solid mixed panel. | `web/app/src/sidebar/MixedFilaments.tsx:113` draws the row with `swatchStyle(swatches[index])`, so a gradient mixed slot now renders the core ramp as a vertical fade with middle-band ink; non-gradient rows keep the solid blend. Component chips at `:130` use `swatchStyle` on physical swatches. `MixedFilamentDialog.tsx:65,77` shows component chips; its edit dialog also renders a preview (`data-testid="mixed-filament-preview"`) through `swatchStyle(preview)` from the slot's `SlotColours`. |
| Colour-painting palette | `GLGizmoMmuSegmentation::draw_color_button` (`GLGizmoMmuSegmentation.cpp:331-360`) draws `gradient_of(idx - 1)` with `draw_gradient_ramp` (`:353-355`) and takes ink from the middle band (`:343-346`). It is used for the Filaments row (`:460`), remap source buttons (`:1028`) and remap destination buttons (`:1075`). The cache refreshes in `init_extruders_data` (`:116-117`, `:217-227`). | `web/app/src/viewport/ColorPaintingPanel.tsx:39` builds `swatches` with `slotColours`; the Filaments row (`:78`), remap source (`:229`), remap bubble (`:234`) and remap destination (`:271`) all use `swatchStyle`, so a gradient mixed slot draws the vertical core ramp with middle-band ink and the other slots keep their solid/horizontal style. |
| Filament strip of the assembly view | `GLCanvas3D::_render_paint_toolbar` (`GLCanvas3D.cpp:11602`; ramp at `:11675-11691`) reads `get_filament_gradient_ramps` and calls `ImGuiWrapper::draw_gradient_ramp` over the filament button; the number and preset labels take contrast from the middle band (`:11709-11710`). This canvas is `CanvasAssembleView`'s paint toolbar. | No filament strip and no assembly-view canvas strip exist on this branch. `web/app/src/viewport/PlaterToolbar.tsx:300-302` renders the Assembly View toolbar item disabled, and `AssemblyTool.tsx` is the `GLGizmoAssembly` transform/measure panel only. The strip is on the assembly branch and uses the same `swatchStyle` when it lands. |
| Preview legend | **No ramp in the original.** `GCodeViewer::render_legend` (`GCodeViewer.cpp:4039`) draws solid swatches with `add_swatch` (`:130-145`; calls at `:4146`, `:4769`, `:4825`, `:4845`, ColorPrint rows at `:4938` and `:5034`). The colours come from `shown_filament_color` (`:3225`) over `get_extruder_colors_from_plater_config` (`Plater.cpp:21941-21953`), which returns one colour per slot. `GCodeViewer.cpp` contains no `get_filament_gradient_ramps` or `draw_gradient_ramp` call. | `web/app/src/preview/LegendFilament.tsx:74` draws `<span className="legend-swatch" style={{ background: css(color) }} />` from `FilamentLegend.rows[].color`; `web/app/src/preview/Legend.tsx:118` draws role swatches solid. The legend data is `crates/ares-vgcode/src/filament_legend.rs:80-92,100` through `crates/ares-wasm/src/filament_legend.rs:117`. Solid, matching the original. |
| Combo boxes and selector menus | `apply_extruder_selector` (`wxExtensions.cpp:799-825`) fills a `BitmapComboBox` from `get_extruder_color_icons(use_thin_icon)`, so every item carries the ramp bitmap. `DynamicFilamentList::update` (`Plater.cpp:1393-1402`) uses the same icons for the dynamic feature-filament choices registered at `Plater.cpp:2787-2795`. Other icon users include `GUI_Factories.cpp:1159,1938,2594`, `ExtraRenderers.cpp:318`, `ObjectDataViewModel.cpp:448`, `GUI_ObjectTable.cpp:2867`, `IMEXFilamentPickerPopover.cpp:79` and the merge menu at `Plater.cpp:4748`. | `web/app/src/sidebar/OptionControl.tsx:75,88`, `FilamentAssignment.tsx:21,73`, `FilamentCell.tsx:28-30`, `filamentOptions.ts:54,69`, `LayerTickMenu.tsx:44,80` and `LayerSlider.tsx:78` go through `slotColours` and `swatchStyle`, so their filament choices and cells now draw the vertical core ramp with middle-band ink. `PresetCombo.tsx:117` draws preset option swatches as solid `preset.colour` (mixed slots are not presets there). |
| Nearby ramp surfaces outside the six | `MixedFilamentDialog.cpp:685-710` draws the edit dialog preview with `sample_gradient_ramp` and `fill_gradient_ramp_rect`, using the dialog's direction and curve. `PublishSettingsDialog.cpp:238-270` (`mixed_filament_chip_bitmap`) and `:281-330` (`mixed_filament_tab_bitmap`) use `mixed_gradient_ramp` through `get_extruder_color_icon`, so the publish material chip and its tab strip are vertical ramps; `:568` and `:1363,2473` reuse the chip. | `MixedFilamentDialog.tsx:65-85` shows component chips and, in the edit dialog, a `swatchStyle` preview of the slot (`data-testid="mixed-filament-preview"`). The publish dialog exists on this branch: its material, mixed-tab and warning chips use `slotStyle` from `swatchStyle` with `gradientRamps` from the core `FilamentSlot.gradientRamp` (`PublishDialogTabs.tsx:77`, `PublishDialogPages.tsx:44,102`, `PublishWarningDialog.tsx:29`), and its gradient preview is the core curve plot (`PublishDialogMixed.tsx:140-186`). The non-gradient ratio bar at `PublishDialogMixed.tsx:27` uses `linear-gradient(90deg, ...)`, matching the original's left-to-right `draw_mixed_ratio_blend_bar` (`FilamentBitmapUtils.cpp:785-816`). |

## Smallest core answer and page style

The page needs no new colour maths. The core already owns both halves of the recipe:

- `crates/ares-core/src/options/mixed_gradient.rs:43` parses the curve anchors
  (`parse_curve`) and validates `filament_mixed_gradient_range` through `range_error`.
- The curve sampler is currently private at
  `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed/gradient/curve.rs:3-75`
  (`Curve::new`, `Curve::sample`, `default_tangents`) on this line; the accepted extraction on
  the publish branch moved it next to `parse_curve`. That move is the first step here so the
  slicer and every swatch share one curve implementation, not a second copy.
- `crates/ares-core/src/filament_mixer/mod.rs:19` already provides `blend_color_multi` and
  its measured blend table.

Add beside `parse_curve` one `mixed_gradient_ramp` matching
`FilamentBitmapUtils.cpp:215-284`: return an empty list unless the slot is a mixed gradient
with two components; resolve the curve (custom, else range line with `(0, 1)` guards, else
`0.10 -> 0.90`); sample 64 bands at `(i + 0.5) / 64`; blend the two component colours with
weights scaled by `10000` through `blend_color_multi`; keep bottom-to-top order. Put a
`gradient_ramp: Vec<String>` on `FilamentSlot`
(`crates/ares-core/src/plater/physical_slots.rs:73-86`), fill it in
`Project::filament_slots` (`crates/ares-core/src/project/domain/slot_view.rs:81`) from the
slot's `filament_colour` components and raw range/curve, and let the existing camelCase
serialization expose `gradientRamp` to `web/packages/ares-wasm-js/src/filamentSlots.ts`.
That is the only new core output; the page never reads the curve keys itself.

On the page, `state/filamentColours.ts` remains the single style entry point:

- `SlotColours` gains `ramp?: string[]`; `slotColours` copies `gradientRamp` from the
  matching `view.slots[index]` (when the view exists, without waiting for `view.edited` so a
  freshly opened project also gets ramps) and leaves the existing primary/colours fallback
  intact.
- `swatchStyle` returns `{ background: "linear-gradient(to top, ...ramp)" }` when `ramp` has
  at least two entries; CSS `to top` puts the first stop at the bottom and the last at the
  top, matching `fill_gradient_ramp_rect`. Otherwise it keeps today's solid/horizontal rules.
- Every existing consumer that already calls `slotColours` and `swatchStyle` gets the fade
  without a second helper: FilamentSection physical rows, MixedFilaments rows, component
  chips, FilamentAssignment, FilamentCell, filamentOptions/OptionControl, ColorPaintingPanel
  and LayerTickMenu. `PresetCombo` option swatches stay preset-only; `LegendFilament` stays
  solid because the original does; the publish material/tab chips and the mixed dialog edit
  preview use the same `gradientRamp` through `swatchStyle`; the assembly strip gets the fade
  on the branch that owns it. Label contrast can reuse the middle entry of `ramp` where a swatch number is
  drawn, after the visual change is reviewed.
