# Phone dialogs, popups and tool panels

Inventory of every modal, popup and tool panel reachable from the page. "Tested" means covered by
`web/e2e/dialogs.mobile.spec.ts` at 390 x 844 with the phone touch profile (`pixel`).

| Window / panel | Finger opener | Source | Tested |
|---|---|---|---|
| Printer settings | sidebar → Edit printer settings | sidebar/SettingsDialog.tsx | yes |
| Filament settings | sidebar → Filament 1 actions → Edit | sidebar/SettingsDialog.tsx | yes |
| Filament selection | sidebar → Set filaments to use | sidebar/FilamentDialog.tsx | yes |
| Create Filament | Filament selection → Custom Filaments → Create New | sidebar/CreateFilamentDialog.tsx | yes |
| Create Printer | sidebar → Printer preset → Create Printer | sidebar/CreatePrinterDialog.tsx | yes |
| Create Nozzle | sidebar → Printer preset → Create Nozzle for Existing Printer | sidebar/CreatePrinterDialog.tsx | yes |
| Flushing volumes | sidebar → Flushing volumes | sidebar/FlushingVolumesDialog.tsx | yes |
| Save preset (process/filament/printer) | sidebar → Save As | sidebar/SaveProcessDialog.tsx, SaveFilamentDialog.tsx | yes (process) |
| Color Picker | sidebar → filament swatch | sidebar/ColourPickerDialog.tsx | yes |
| Preferences | Help menu → Preferences | shell/PreferencesDialog.tsx | yes |
| Keyboard Shortcuts | Help menu → Keyboard Shortcuts | shell/ShortcutsDialog.tsx | yes |
| Shortcut capture | Keyboard Shortcuts → edit a shortcut | shell/ShortcutCaptureDialog.tsx, ShortcutQuestionDialog.tsx | no |
| About Ares | Help menu → About Ares | shell/AboutDialog.tsx | yes |
| Object/Part Settings | sidebar → View all object's settings | shell/ObjectTableDialog.tsx | yes |
| Object process settings | sidebar → Object process settings | sidebar/ProcessSection.tsx, ProcessSettings.tsx | yes |
| Plate Settings / layer ranges | plate menu → Plate settings | sidebar/PlateSettingsDialog.tsx, LayerRanges.tsx | yes |
| Plate name | plate menu → Rename plate | shell/PlateNameDialog.tsx | yes |
| Plate grouping | plate menu → Plate grouping | sidebar/PlateGroupingDialog.tsx | no |
| Bed Shape | sidebar → Expert mode → Edit printer settings → Set... | shell/BedShapeDialog.tsx | yes |
| Clone | object menu → Clone | sidebar/CloneDialog.tsx | yes |
| Copies | object list cube10 right-click → Set number of instances... | sidebar/CopiesDialog.tsx | yes |
| Primitive size | canvas empty right-click → Add Primitive → Cube | shell/PrimitiveSizeDialog.tsx | yes |
| Rename | object list cube10 right-click → Rename | shell/RenameDialog.tsx | yes |
| Step mesh | object menu → Split to objects | shell/StepMeshDialog.tsx | no |
| Mixed Filament | sidebar → Add Mixed Filament | sidebar/MixedFilamentDialog.tsx | yes |
| Nozzle count | printer menu → Nozzle count | sidebar/NozzleCountDialog.tsx | no |
| Purge mode | sidebar → Purge mode | sidebar/PurgeModeButton.tsx | no |
| Plate filament sequence | Plate Settings → custom sequence | sidebar/LayerRanges.tsx | no |
| Delete preset confirmations | sidebar → Delete | sidebar/ProcessSettings.tsx, SettingsDialog.tsx | no |
| Mixed sublayer / field rules | object menu → mixed sublayer / rule editor | shell/MixedSublayerDialog.tsx, sidebar/fieldRules.tsx | no |
| File archive / project drop | File menu → open archive; drop project | shell/FileArchiveDialog.tsx, ProjectDropDialog.tsx | no |
| Unsaved changes | edit layer_height then choose another process preset | shell/UnsavedChangesDialog.tsx | yes |
| Preset save names | Save As with several presets | shell/PresetSaveNamesDialog.tsx | no |
| Notice / engine crash / part message | app errors or unsupported parts | shell/NoticeDialog.tsx, EngineCrashDialog.tsx, PartMessageDialog.tsx | no |
| Model file prompts | open model with missing parts/options | shell/ModelFilePromptDialog.tsx, ModelFileQuestionDialog.tsx | no |
| Print host | Print host menu | shell/PrintHostDialogs.tsx | no |
| Spiral vase | object menu → Spiral vase | shell/SpiralVaseDialog.tsx | no |
| Split auto drop / split message | object menu → Split | shell/SplitAutoDropDialog.tsx, SplitMessageDialog.tsx | no |
| Arrange | toolbar Arrange | viewport/ArrangeMenu.tsx | yes |
| Layer height | toolbar layer slider | viewport/LayerHeightPopup.tsx | no |
| Cut | object toolbar Cut | viewport/CutPanel.tsx | yes |
| Simplify | object menu → Simplify Model | viewport/SimplifyPanel.tsx | yes |
| Brim ears | object selected → toolbar Brim ears | viewport/brimEars/BrimEarsPanel.tsx | yes |
| Measure | toolbar Measure (object selected) | viewport/measure/MeasurePanel.tsx | yes |
| Assembly | object selected with added part → toolbar Assemble | viewport/measure/AssemblyTool.tsx | yes |
| Color painting | object toolbar Color painting | viewport/ColorPaintingPanel.tsx | no |
| Seam painting | object selector → toolbar Seam painting | viewport/SeamPaintingPanel.tsx | yes |
| Support painting | object selector → toolbar Support Painting | viewport/SupportPaintingPanel.tsx | yes |
| Fuzzy skin | object selector → toolbar Paint-on fuzzy skin | viewport/FuzzySkinPaintingPanel.tsx | yes |
| Setup wizard | sidebar → Printer preset → Select/Remove printers → Next → Finish | wizard/SetupWizard.tsx, FilamentPage.tsx | yes |
| Layer tick dialogs | preview layer tick | preview/LayerTickDialogs.tsx | no |
| All plates stats | preview stats | preview/AllPlatesStats.tsx | no |

## Tool windows and long press

Below 640 px a tool's window stands at the bottom edge so that the finger still reaches the model above it; touch drags move the model, not the window.
iOS sends no context menu event on a long press, so the app sends `contextmenu` itself after 600 ms of a resting finger and keeps the menu open until the finger leaves.
