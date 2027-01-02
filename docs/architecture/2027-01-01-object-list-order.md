# Dragging object-list rows (TODO 826)

The original moves an object within its plate or a part within its object by dragging the row (`GUI_ObjectList.cpp:1938-2180`). In the 2.5.5 window the build item order and the plate model-instance list are stable across saves; the order of `model_settings.config` object definitions and of `<assemble_item>` entries changes from run to run, so tests compare those two lists as sets.
