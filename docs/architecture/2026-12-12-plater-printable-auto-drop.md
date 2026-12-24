# Native plater Printable and Auto-Drop check items

This specification ports the model-data behavior behind OrcaSlicer's two
object-menu check items, Printable and Auto-Drop, in both menu bodies:
the single-object menu toggles and the multi-object menu setters. The
source boundary is OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

The check items are `MenuFactory::append_menu_item_printable`
(`GUI_Factories.cpp:998-1025`) and
`MenuFactory::append_menu_item_auto_drop` (`GUI_Factories.cpp:1027-1042`)
in the object menu (`create_extra_object_menu`, `:1745-1795`, items at
`:1784-1785`), and `append_menu_item_set_printable`
(`GUI_Factories.cpp:2640-2665`) / `append_menu_item_set_auto_drop`
(`GUI_Factories.cpp:2670-2691`) in the multi-selection menu
(`multi_selection_menu`, `:2190-2260`, items at `:2239-2240`). The two
menus call different bodies, and the port keeps both bodies exactly,
including their difference in grounding (below).

1. Object-menu Printable enters `ObjectList::toggle_printable_state`
   (`GUI_ObjectList.cpp:7172-7227`). The new value is the negation of the
   first selected item's instance printable flag (an object item reads
   instance 0; an instance item reads that instance). Each selected
   object item then sets every instance of its object, and each selected
   instance item sets only that instance, to the new value
   (`ModelInstance::printable`, `libslic3r/Model.hpp:1431`).
2. Object-menu Auto-Drop enters `ObjectList::toggle_auto_drop`
   (`GUI_ObjectList.cpp:7229-7266`). The new value is
   `!Selection::get_auto_drop()`; `get_auto_drop`
   (`Selection.cpp:637-655`) is false when any selected object has
   Auto-Drop off. Every selected object's shared
   `ModelObject::auto_drop` flag (`Model.hpp:405`) takes the new value,
   and when the new value enables Auto-Drop the object is grounded at
   once through `ModelObject::ensure_on_bed` with
   `allow_negative_z=false` (`Model.cpp:1896-1921`: every instance
   shifts by `-min_z`).
3. Multi-menu Printable enters `Selection::set_printable`
   (`Selection.cpp:606-635`) with the value `!all_printable` computed
   over the selected object/instance items (`GUI_Factories.cpp:2648-2660`):
   every instance of every touched object takes the value.
4. Multi-menu Auto-Drop enters `Selection::set_auto_drop`
   (`Selection.cpp:658-685`) with `!get_auto_drop()`: the shared object
   flag takes the value on every selected object. Unlike the object-menu
   body it does **not** ground the objects; that asymmetry is upstream
   behaviour and is preserved.
5. Both ObjectList bodies take one undo snapshot per invocation
   (`take_snapshot("")`). The check state shown by each menu item is the
   first-selected-item (object menu, instance 0 for an object item) or
   the all-selected value (multi menu) computed above.
6. Shortcuts: `V` (TogglePrintable, PLATER | OBJECT_LIST,
   `Shortcuts.cpp:91`) reaches the same `toggle_printable_state` body
   from the 3D scene (`GLCanvas3D.cpp:4231` posts
   `EVT_GLCANVAS_PRINTABLE`, bound at `Plater.cpp:8105`) and from the
   object list (`GUI_ObjectList.cpp:1892`). `D` (ToggleAutoDrop,
   OBJECT_LIST only, `Shortcuts.cpp:92`) reaches `toggle_auto_drop`
   only from the object list (`GUI_ObjectList.cpp:1893`); it is not
   bound in the 3D scene.
7. Persistence: `printable` round-trips as the 3MF build-item attribute.
   `auto_drop` round-trips as the object metadata attribute
   (`bbs_3mf.cpp:8313` write, `:4502` parse), which wins over the legacy
   build-item attribute shared by all instances of an object
   (`:2263-2270`, `:4131-4132`).

## Rust destination

Four session operations in `crates/ares-core/src/plater/`, one per
upstream body:

- `toggle_printable(target)`: the target is one object item (instance
  unset) or one instance item. The new value negates the target
  instance's flag (instance 0 for an object item); an object item sets
  every instance of the object, an instance item sets only itself.
- `set_printable(selection, value)`: every instance of every selected
  object takes `value`.
- `toggle_auto_drop(targets)`: the new value is negated
  `get_auto_drop` over the targets (false when any target object has
  Auto-Drop off, read from the object carrier). Every instance of every
  target object takes the value (the Ares per-instance carrier of the
  one object flag, first-instance-derived on save, matching the
  load/save round-trip above); when the value enables Auto-Drop, each
  target object grounds by its first instance's minimum Z, the
  `ensure_on_bed(false)` port.
- `set_auto_drop(selection, value)`: every instance of every selected
  object takes `value`, with no grounding.

The WASM bindings, worker protocol, public TypeScript declarations, and
the web session state layer carry the four operations beside the Drop
and Center operations. The web object menu shows both check items in
the single-target branch (checked from the target instance, instance 0
for an object item) and in the multi-object branch (checked from the
all-selected values). For a multi-volume selection the menu shows the
multi-selection Auto Drop setter only (not Printable, and the single part
menu has no Auto Drop item), computed over the unique selected objects
and applied through `set_auto_drop`; it takes the upstream snapshot
`"Set Selection Auto-Drop Enabled"` or `"Set Selection Auto-Drop Disabled"`. Each invocation is one web undo step through the
existing snapshot pattern. The `V` shortcut calls the object-menu
toggle for the current web selection target, matching its 3D-scene
binding to the same body; `D` is not bound, matching its
object-list-only upstream binding.

## Oracle and tests

The standalone oracle is `tools/chain-probe/printable-auto-drop.cpp` in
both lanes (official/seeded). It loads a 3MF through
`Model::read_from_archive`, applies one mode's libslic3r mutation
(instance/object printable writes; the shared `auto_drop` write with
`ensure_on_bed(false)` only in the object-menu toggle mode; the plain
shared write in the multi setter mode), stores with `store_bbs_3mf`,
reloads, and slices the whole model through `Print` where the result is
printable. The parity tests drive the public web session against the
probe in both lanes: printable off by object item and by instance item,
printable back on, Auto-Drop on (grounding), Auto-Drop off, and the
multi-object setters over mixed states, each comparing the scene flags
and transforms and the whole G-code where printable; an undo witness
toggles and undoes back to the control G-code.

Fixtures are generated from the tracked grounded two-object fixture by
`tools/chain-probe/printable-auto-drop-fixture.py`: a floating
one-object variant (`auto_drop="0"` in model_settings, instance
lifted), a floating two-object variant, an unprintable-first-object
variant, and a one-object two-instance variant.

## Deferred scope

- The `D` shortcut (object-list-only upstream).
- GUI selection and notification work beyond the web undo step.
