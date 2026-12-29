/**
 * Row ids whose actions exist in the browser. Every other source row must be in the
 * Gap list of docs/architecture/web-shortcuts.md; the source-verification test fails
 * when a row is in neither.
 */
export const IMPLEMENTED_SHORTCUTS = [
  "Preferences",
  "OpenProject",
  "ImportModel",
  "SlicePlate",
  "ExportSlicedFile",
  "KeyboardShortcuts",
  "Undo",
  "Redo",
  "Cut",
  "Copy",
  "Paste",
  "DeleteAll",
  "Arrange",
  "ArrangePlate",
  "Orient",
  "OrientPlate",
  "TogglePrintable",
  "CloneSelected",
  "ZoomIn",
  "ZoomOut",
  "ViewDefault",
  "ViewTop",
  "ViewBottom",
  "ViewFront",
  "ViewRear",
  "ViewLeft",
  "ViewRight",
  "GizmoMove",
  "GizmoRotate",
  "GizmoScale",
  "GizmoFlatten",
  "GizmoCut",
  "GizmoFdmSupports",
  "GizmoSeam",
  "GizmoFuzzySkin",
  "GizmoBrimEars",
  "ToggleGcodeWindow",
  "ToggleOneLayerMode",
  "SwitchView",
] as const;

export type ImplementedShortcutId = (typeof IMPLEMENTED_SHORTCUTS)[number];
