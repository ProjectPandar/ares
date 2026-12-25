# Object list clipboard: process settings and height ranges

A source-cited rewrite of `ObjectList::Clipboard` (OrcaSlicer v2.5.0). The clipboard for objects and
parts is in `web-plate-copy-paste.md` and `2026-12-25-plater-paste-parts.md`.

## Upstream boundary

| Upstream | Rust and web |
| --- | --- |
| `ObjectList::Clipboard` (`GUI_ObjectList.hpp:120-138`) | `SettingsClipboard`, `plater/settings_clipboard.rs` |
| `copy_settings_to_clipboard`, `paste_settings_into_list` (`GUI_ObjectList.cpp:1367-1463`) | `copy_settings`, `paste_settings` |
| `copy_layers_to_clipboard`, `paste_layers_into_list` (`:1309-1365`) | `copy_layer_ranges`, `paste_layer_ranges` |
| `copy_to_clipboard`, `paste_from_clipboard` (`:1783-1818`), `Plater::can_paste_from_clipboard` (`Plater.cpp:24002-24026`) | `state/clipboard.ts`, `state/settingsClipboard.ts` |
| "Copy Process Settings", "Paste Process Settings" (`append_menu_item_per_object_process`, `GUI_Factories.cpp:2510-2532`) | `ObjectMenuSettings.tsx` |
| `add_layer_root_item`, `add_layer_item` (`GUI_ObjectList.cpp:3558-3574`, `:4874-4891`) | `ObjectLayerRanges.tsx` |

## Settings

A copy holds the object's settings, with the part's own settings over them. A paste replaces all settings
of each target except its filament.

On an object the copied settings are set as they are. On a part they are made to work as they did at
the source:

1. A copied setting is inherited when the target object's value, or else the process preset's, equals it.
2. Every setting of the target object that is not inherited in this way gets the preset's value on the
   part.
3. The copied region settings are set on the part. Object settings cannot be.

Step 1 leaves an inherited setting out for the first part only; Native sets it on the other parts, where
it changes nothing.

The preset's values come from the same composition as Save Project, so unsaved edits count.

The menu offers Paste when the copy and the first selected row are of one kind. Paste of the Edit menu
does not compare the kinds.

## Height ranges

An object with height ranges lists a "Layers" row and a row for each range with a filament. Copying the
"Layers" row replaces the copied ranges; copying range rows adds to them. A paste adds the ranges to the
object. A range that the object has with the same limits keeps its settings. The object goes onto the
bed as after any change.

The rows do not react to Delete, and Cut copies them. A copy of objects or parts forgets copied settings
and ranges.

## Differences and deferred

- Native pastes settings onto a height range too. That takes away its layer height, and the next slice
  reads the missing value (`Slicing.cpp:259`). Ares does not paste settings onto a range.
- Native also writes the object settings of step 2 to the part, where slicing never reads them. Ares
  parts hold region settings only.
- Native takes an undo step for a settings paste onto an instance row, which changes nothing. Ares does
  nothing.
- The height range rows cannot be edited or deleted, and have no filament cell.
- Native refuses to select object and part rows together (`check_last_selection`,
  `GUI_ObjectList.cpp:5505-5560`), so there is no clipboard action to port for such a selection.

## Tests

`plater_settings_clipboard` and `plater_layer_range_clipboard` cover which settings and ranges a paste
leaves on each target in the saved file, and undo. The `orca_parity` cases slice each kind of paste
against Native's slice of the project written by hand. `plateSettingsClipboard.spec.ts` covers the menu
items, the rows, the shortcuts and undo.
