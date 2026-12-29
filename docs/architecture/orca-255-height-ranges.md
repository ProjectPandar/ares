# OrcaSlicer 2.5.5 height range editing in Ares

This slice ports the object list's height range modifier (`layers_editing` and the
range panel) from OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).
The v2.5.0 files in the same area are unchanged in behaviour; only unrelated UI
fixes and a nil-vector guard in `Tab.cpp` differ.

## Upstream boundary

- `src/slic3r/GUI/GUI_ObjectLayers.cpp`, `GUI_ObjectLayers.hpp`:
  `ObjectLayers::create_layer` (Min Z/Max Z callbacks), `create_layers_list`,
  `update_scene_from_editor_selection`, `LayerRangeEditor::get_value`.
- `src/slic3r/GUI/GUI_ObjectList.cpp`: `layers_editing`, `add_layer_range_after_current`,
  `can_add_new_range_after_current`, `edit_layer_range` (bounds), `del_layer_range`,
  `del_layer_from_object`, `del_layers_from_object`, `get_default_layer_config`,
  `get_min_layer_height`, `get_max_layer_height`, `copy_layers_to_clipboard`,
  `paste_layers_into_list`, and the selection changes that clear the scene hint.
  The layer-height overload of `edit_layer_range` has no caller in v2.5.5 (the
  editor is commented out, `GUI_ObjectLayers.cpp:165-186`) and is not ported;
  range layer height is edited on the range settings tab (slice 1b).
- `src/slic3r/GUI/Plater.cpp:22571-22600`, `GUI_ObjectList.cpp:1807-1851`,
  `GUI_ObjectList.hpp:120-137`: copy/cut/paste dispatch and the ObjectList
  clipboard type/cache; `Plater.cpp:22588-22600` takes the paste snapshot
  before asking the object list.
- `src/libslic3r/Model.hpp`: `t_layer_height_range` and
  `t_layer_config_ranges` (`std::map<t_layer_height_range, ModelConfig>`), their
  cereal undo serialization and 3MF save/load.
- `src/slic3r/GUI/Tab.cpp`: `TabPrintLayer` option membership and
  `TabPrintLayer::notify_changed`; `TabPrintModel::reset_model_config` and
  `on_value_change` for range options.
- `src/slic3r/GUI/GLCanvas3D.cpp`: `handle_layers_data_focus_event` and
  `handle_sidebar_focus_event`; `src/slic3r/GUI/Selection.cpp`:
  `render_sidebar_layers_hints`.

## Core and session

`crates/ares-core/src/project/layer_config_ranges/edit.rs` adds the range
constructors, the shared bounds rule `edit_layer_range_bound(range, side, value)`
and option token helpers. The web editor calls that rule through `ares-wasm`
before taking a snapshot; core `edit_layer_range_bounds` then applies the returned
range. `project/domain/layer_ranges.rs` owns the range map edits and
`project/domain/layer_range_clipboard.rs` owns the range clipboard, preserving
original map order and replacement semantics. The clipboard cache lives on
`PlaterSession` (`ObjectList::m_clipboard` is not part of undo). Copying whole
objects resets the range clipboard type and cache; copying a Layers root clears
and replaces the cache even when it is empty; copying one range after another
adds to it. Range edits ride through `PlaterEdits`, so save/load, undo snapshots
and slicing read the same project state.

Option membership follows the original tab key sets: the existing
`PrintObjectConfig` and `PrintRegionConfig` field memberships in `options`, plus
`Preset::print_options` (`is_print_option`). `options/membership.rs` exposes the
object, part and range predicates; the laid-out page keys are the web app's
existing `processLayout.ts` extraction of `TabPrint::build`. The real-source
probe extracts the class keys and layout strings from the pinned sources so the
test asserts both against the original rather than duplicating lists. The
pinned v2.5.5 sources have 134 active `PrintObjectConfig` keys and 175
`PrintRegionConfig` keys (commented-out macro lines are not class keys), 395
`Preset::print_options` keys and 378 executable `TabPrint::build` layout keys;
the object tab lays out 296 keys (128 object-class and 167 region-class), the
part tab 167 and the height range tab 168. The web layout file has exactly the
same 378 keys.

`TabPrintLayer::notify_changed` is reproduced in `reset_layer_range_options` and
in `set_layer_range_option`: when an option change or reset leaves a range
without `layer_height`, the inherited object/global layer height is written
back. Reset erases only the range tab's keys, matching
`intersect(m_keys, config.keys())`.

## Undo boundaries

The browser takes exactly the snapshots the original takes:

| Action | Snapshot |
|---|---|
| Add Height Range Modifier with no existing ranges | `Add layers` |
| Min Z / Max Z change | `""` |
| Add range (+): append, split or fill gap | `""` (the split's inner `Remove height range` is swallowed by the outer `""` scope) |
| Remove range (− or Delete on a range row) | `Remove height range` |
| Delete all ranges from the Layers root | none |
| Copy ranges | none |
| Cut ranges (`Plater::cut_selection_to_clipboard`) | `Cut Selected Objects` (the original only copies the ranges) |
| Paste ranges (`Plater::paste_from_clipboard`, snapshot before asking the object list) | `Paste From Clipboard` |
| Range option set/revert/reset (core setters) | `Change Option <key>` / `Reset Options` in the settings slice |

`add_layer_range_after_current` asks the core plan (`can_add_new_range_after_current`
in the original) before taking its snapshot: a `+` with no room is a no-op and
does not cut the redo stack.

## Scene hint planes

While a range field has focus, two planes are drawn at the range's min/max Z
around the selected object's bounding box with a 10 mm XY margin
(`Selection::render_sidebar_layers_hints`). The Min plane is solid green
(`0, 174/255, 66/255`) exactly while Min is edited, and the Max plane exactly
while Max is edited, from above and from below; `type = none` leaves both
transparent grey `(0.8, 0.8, 0.8, 0.5)`. Only draw order depends on the camera:
looking downward renders the Min plane first and the Max plane second; looking
upward renders Max first and Min second. The implementation is
`web/app/src/viewport/layerRangeHints.ts`; its GL-free unit test
`web/scripts/layer-range-hints.test.mjs` checks both cameras and all three types.

Selecting a range row or focusing a Min/Max field calls
`GLCanvas3D::handle_layers_data_focus_event`, which resets all gizmo states
(`GLCanvas3D.cpp:6250-6256`): the web closes any open gizmo on those actions.
Selecting the Layers root, changing the object selection or leaving range editing
clears the hint; the range selection and hint are cleared in one store guard
whenever `selectedObject`, `selectedInstance` or `filamentSelection` changes
without a new range selection, so no call site can leave a stale range panel.

Range bounds commit on every blur (including a blur onto a `+`/`−` button); an
action button waits for that pending commit before adding or removing. All edit
errors (parse, bounds rule, wasm/runtime) are shown in the range panel instead
of being swallowed.

## Deliberate omissions and differences

- The first-use "Edit Process Settings" tip shown when switching to the object
  tab changes no data and is omitted; the object menu still selects the Layers
  root directly.
- The mixed-colour-sublayer warning raised by `layers_editing` shares the
  variable-layer-height do-not-show-again flag in the web app
  (`no_warn_mixed_sublayer_variable_layer`).
- Negative bound text: `LayerRangeEditor::get_value` shows "Invalid numeric."
  in both, but the original then still applies the returned negative value
  (e.g. `-1` as Min Z); Ares refuses the value and performs no edit.
- Non-numeric text: the original returns an uninitialised `coordf_t` after the
  error dialog; Ares refuses the value with no edit.
- Only one range row can be selected. The original supports multi-row layer
  selection and deletes them with a `"Delete selected"` snapshot; that
  multi-selection behavior is deferred.
- Range settings pages, field rules and reset arrow are slice 1b. Full object
  and part settings pages and the object/part table remain later slices; no
  second rule set is introduced.

## Verification

- `tools/chain-probe/layer-ranges-cut.py` extracts the pinned
  `GUI_ObjectList.cpp` and `GUI_ObjectLayers.cpp` functions verbatim into the
  probe; `crates/ares-cli/tests/orca_parity/layer_ranges.rs` compares fixed and
  80 deterministic random operation sequences over random range maps, including
  equal keys, overlaps, limits around `old + new - EPSILON` and per-range
  extruder values. The removed layer-height editor overload is no longer in the
  probe or test sequences; the bounds rule has its own test. The probe includes
  the original class key and layout string sets for the membership test.
- `crates/ares-cli/tests/orca_parity/layer_ranges_slice.rs` saves edited
  projects through `PlaterSession` and compares `Metadata/layer_config_ranges.xml`
  and whole sliced G-code with Native; it also loads projects saved by the
  original 2.5.5 and 2.5.0 windows (`tests/parity/object-layer-ranges/gui-window-*.3mf`,
  produced by `gui-probe`) and compares save and slice output.
- `web/e2e/heightRanges.spec.ts` drives the browser flow (object menu add,
  bounds edit both ends, split, gap fill, remove, undo/redo, save, reopen,
  slice), and the captures are checked against Native by the parity runner.
- `web/e2e/heightRangeReview.spec.ts` covers the last-copy clipboard (ranges vs
  objects, object copy resetting the range cache, single-range accumulation,
  paste snapshot), blur-then-button commit, stale range clearing, gizmo closing
  on range focus and a no-room `+` preserving the redo stack.
- `web/scripts/layer-range-hints.test.mjs` is the GL-free hint plane state test.
