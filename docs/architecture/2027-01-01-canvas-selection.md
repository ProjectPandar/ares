# Selecting by click in the 3D view (TODO 814)

Measured against OrcaSlicer 2.5.5 (`GLCanvas3D.cpp`, `Selection.cpp`, `GLGizmosManager.cpp`) and Ares at `4881bf30a3`.
Fixture: `tests/parity/canvas-selection/four-objects.3mf` — A has Part 1, Part 2 and a modifier; B has two copies (Instances 1 and 2) of Part 1 and Part 2; C and D are single cubes, all on plate 1.

Window run: `w12-814final` (`~/ares-evidence/w36/todo668/w12-814final/screenshots/`), 2.5.5, Objects tab open; one list screenshot per case (`1.png`…`12b.png`). The window was run with Openbox's Alt+Left mouse bindings removed so Alt+click reached the application.

Ares today ignores mouse modifiers and the open tool in picking: any left click on a volume calls `onPick(objectId)` → `selectObject`, so it replaces the selection with that one whole object; an empty click clears it.

| case | original (rows selected afterwards) | Ares today | source line |
| --- | --- | --- | --- |
| 1. A; Ctrl+C; Ctrl+C again | A | C (first Ctrl+C replaces A with C; second keeps C) | `GLCanvas3D.cpp:5220-5224`, `Selection.cpp:193-243`, `Selection.cpp:261-280` |
| 2. A, Ctrl+C, then plain click on A | A and C (plain click on selected keeps both) | A | `GLCanvas3D.cpp:5239-5246`, `Selection.cpp:193-243` |
| 3. A, Ctrl+C, plain click on D | D alone | D | `Selection.cpp:193-243` |
| 4. first copy of B; Ctrl+second copy; Ctrl+first copy | second copy of B (Instance 2) | first copy of B (Instance 1) | `GLCanvas3D.cpp:5220-5224`, `Selection.cpp:261-280`, `Selection.cpp:328-350` |
| 5. nothing; Alt+Part 1; Alt+Part 2; Alt+Part 2; Alt+Part 1 | Part 1 of A (the only remaining part stays) | A | `GLCanvas3D.cpp:5225-5238` |
| 6. A selected; Alt+Part 1 | Part 1 of A | A | `GLCanvas3D.cpp:5239-5249` |
| 7. Alt+Part 1, then Ctrl+C | C alone (part of another object drops the old part selection) | C | `GLCanvas3D.cpp:5239-5246`, `Selection.cpp:204-220` |
| 8. Alt+Part 1; plain click Part 1; plain click Part 2 | A whole object (plain click on Part 1 changes nothing; Part 2 selects the instance) | A | `GLCanvas3D.cpp:5239-5246`, `Selection.cpp:193-243` |
| 9. plain click A's modifier; then Ctrl+Part 1 of A | A whole object (modifier is a part; Ctrl+normal part drops it and selects the instance) | A | `Selection.cpp:193-243` |
| 10. Rotate open: Ctrl+C. Move open: Ctrl+C | Rotate: C stays selected. Move: C is removed, nothing selected | C in both | `GLGizmosManager.cpp:640-643`, `GLCanvas3D.cpp:5212-5216`, `GLCanvas3D.cpp:5220-5224` |
| 11. Shift+click on C while A is selected | C alone | C | `GLCanvas3D.cpp:5239-5246`, `Selection.cpp:193-243` |
| 12. A selected: Shift+click empty space; Rotate open, Ctrl+click empty space | A stays selected in both | nothing selected (empty click clears) | `GLCanvas3D.cpp:5525-5527` |

## Source and window

No case differs between the cited source and the 2.5.5 window. The window confirms the source rules: Ctrl on a selected object removes it; a plain click on an already selected object leaves a multi-selection intact; Alt selects one part and only removes it when another part of the same copy is selected; switching from a modifier/part to a normal part resets to Instance mode; Ctrl is ignored while Rotate is open but works while Move is open; Shift and an open tool with Ctrl prevent empty-space deselection.

## Open difference

| open row | original | Ares today | source |
| --- | --- | --- | --- |
| selection moment | selects at mouse DOWN on a volume (`GLCanvas3D.cpp:5208-5267`) | selects at mouse UP without a drag (`picking.ts`, 4 px threshold) | `GLCanvas3D.cpp:5208-5267`, `web/app/src/viewport/picking.ts` |
