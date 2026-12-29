import { arrange } from "../state/arrange";
import { exportGcode } from "../state/gcodeExport";
import { slicePlate } from "../state/actions";
import {
  canCloneObjects,
  canCopyObjects,
  canPasteClipboard,
  copyObjects,
  cutObjects,
  pasteClipboard,
  selectedInstanceKeys,
} from "../state/clipboard";
import { autoOrient, deleteAllObjects } from "../state/plates";
import { togglePrintableSelection } from "../state/printable";
import { toggleGcodeWindow, toggleOneLayer } from "../state/previewActions";
import { useApp } from "../state/store";
import { canRedo, canUndo, redo, undo } from "../state/undoRedo";
import { cutAvailability } from "../state/cutOps";
import type { GizmoMode } from "../viewport/gizmos";
import type { ViewPreset } from "../viewport/camera";
import type { ShortcutMatch } from "./registry";
import type { ImplementedShortcutId } from "./implemented";
import { shortcutHost } from "./host";

export interface ShortcutAction {
  /** Whether the action can run now; the dispatcher calls preventDefault only when this is true. */
  available: (event: KeyboardEvent, match: ShortcutMatch) => boolean;
  run: (event: KeyboardEvent, match: ShortcutMatch) => void | Promise<void>;
}

const state = () => useApp.getState();
const host = () => shortcutHost();
const pageTextSelected = () => {
  const selection = window.getSelection();
  return !!selection && !selection.isCollapsed;
};
const path = () => window.location.hash.replace(/^#/, "") || "/prepare";

const GIZMOS: Partial<Record<ImplementedShortcutId, GizmoMode>> = {
  GizmoMove: "move",
  GizmoRotate: "rotate",
  GizmoScale: "scale",
  GizmoFlatten: "flatten",
  GizmoCut: "cut",
  GizmoFdmSupports: "supportPainting",
  GizmoSeam: "seamPainting",
  GizmoFuzzySkin: "fuzzyPainting",
  GizmoBrimEars: "brimEars",
};

function gizmoAvailable(mode: GizmoMode) {
  const current = state();
  const object = current.scene?.objects.find(({ id }) => id === current.selectedObject);
  return (
    current.selectedObject !== null &&
    (mode !== "cut" || !!cutAvailability(current.scene, current.selectedObject, current.filamentSelection)) &&
    (mode !== "brimEars" ||
      (object !== undefined &&
        (current.selectedInstance === null
          ? object.instances.length === 1
          : current.selectedInstance >= 0 && current.selectedInstance < object.instances.length)))
  );
}

const action = (entry: ShortcutAction): ShortcutAction => entry;
const view = (preset: ViewPreset) =>
  action({
    available: () => !!host().setView,
    run: () => host().setView!(preset),
  });
const gizmo = (entry: ImplementedShortcutId) =>
  action({
    available: () => {
      const mode = GIZMOS[entry]!;
      const can = host().canGizmo;
      return !!can && can(mode) && gizmoAvailable(mode);
    },
    run: () => host().toggleGizmo!(GIZMOS[entry]!),
  });

export const SHORTCUT_ACTIONS: Record<ImplementedShortcutId, ShortcutAction> = {
  Preferences: action({
    available: () => !!host().openPreferences,
    run: () => host().openPreferences!(),
  }),
  OpenProject: action({
    available: () => {
      const s = state();
      return s.engine === "ready" && !s.loadingFile && s.slice.status !== "slicing" && !!host().openProjectDialog;
    },
    run: () => host().openProjectDialog!(),
  }),
  ImportModel: action({
    available: () => {
      const s = state();
      return s.engine === "ready" && !s.loadingFile && !!host().openImportDialog;
    },
    run: () => host().openImportDialog!(),
  }),
  SlicePlate: action({
    available: () => {
      const s = state();
      return (
        s.engine === "ready" &&
        !!s.scene &&
        !s.loadingFile &&
        !s.printerSelectionPending &&
        s.slice.status !== "slicing" &&
        !!host().navigate
      );
    },
    run: () => {
      void slicePlate();
      host().navigate!("/preview");
    },
  }),
  ExportSlicedFile: action({
    available: () => state().slice.status === "done",
    run: () => exportGcode(),
  }),
  KeyboardShortcuts: action({
    available: () => !!host().openShortcuts,
    run: () => host().openShortcuts!(),
  }),
  Undo: action({
    available: () => canUndo(),
    run: () => void undo(),
  }),
  Redo: action({
    available: () => canRedo(),
    run: () => void redo(),
  }),
  Cut: action({
    available: () => canCopyObjects() && !pageTextSelected(),
    run: () => void cutObjects(),
  }),
  Copy: action({
    available: () => canCopyObjects() && !pageTextSelected(),
    run: () => void copyObjects(),
  }),
  Paste: action({
    available: () => canPasteClipboard(),
    run: () => void pasteClipboard(),
  }),
  DeleteAll: action({
    available: () => {
      const s = state();
      return !!s.scene?.objects.length && s.slice.status !== "slicing";
    },
    run: () => void deleteAllObjects(),
  }),
  Arrange: action({
    available: () => {
      const s = state();
      return !!s.arrange && !!s.scene?.objects.length && !s.arranging;
    },
    run: () => void arrange(undefined),
  }),
  ArrangePlate: action({
    available: () => {
      const s = state();
      return !!s.arrange && !!s.scene?.objects.length && !s.arranging;
    },
    run: () => void arrange(state().currentPlate),
  }),
  Orient: action({
    available: () => {
      const s = state();
      if (
        !s.plater ||
        !s.scene?.objects.length ||
        s.slice.status === "slicing" ||
        s.loadingFile ||
        s.arranging ||
        s.orienting
      )
        return false;
      return s.selectedObject === null || s.scene.objects.some(({ id }) => id === s.selectedObject);
    },
    run: () => void autoOrient(false),
  }),
  OrientPlate: action({
    available: () => {
      const s = state();
      return (
        !!s.plater &&
        !!s.scene?.objects.length &&
        s.slice.status !== "slicing" &&
        !s.loadingFile &&
        !s.arranging &&
        !s.orienting
      );
    },
    run: () => void autoOrient(true),
  }),
  TogglePrintable: action({
    available: () => {
      const s = state();
      const first = s.filamentSelection[0];
      if (!s.plater || !s.scene || first?.volume !== undefined || s.slice.status === "slicing") return false;
      const objectId = first?.object ?? s.selectedObject;
      return objectId !== null && s.scene.objects.some(({ id }) => id === objectId);
    },
    run: () => void togglePrintableSelection(),
  }),
  CloneSelected: action({
    available: () => canCloneObjects(),
    run: () => {
      const chosen = selectedInstanceKeys();
      if (chosen.length > 0) useApp.setState({ cloneDialog: chosen });
    },
  }),
  ZoomIn: action({
    available: () => !!host().zoomBy,
    run: () => host().zoomBy!(1),
  }),
  ZoomOut: action({
    available: () => !!host().zoomBy,
    run: () => host().zoomBy!(-1),
  }),
  ViewDefault: view("plate"),
  ViewTop: view("top"),
  ViewBottom: view("bottom"),
  ViewFront: view("front"),
  ViewRear: view("rear"),
  ViewLeft: view("left"),
  ViewRight: view("right"),
  GizmoMove: gizmo("GizmoMove"),
  GizmoRotate: gizmo("GizmoRotate"),
  GizmoScale: gizmo("GizmoScale"),
  GizmoFlatten: gizmo("GizmoFlatten"),
  GizmoCut: gizmo("GizmoCut"),
  GizmoFdmSupports: gizmo("GizmoFdmSupports"),
  GizmoSeam: gizmo("GizmoSeam"),
  GizmoFuzzySkin: gizmo("GizmoFuzzySkin"),
  GizmoBrimEars: gizmo("GizmoBrimEars"),
  ToggleGcodeWindow: action({
    available: () => !!state().slice,
    run: () => toggleGcodeWindow(),
  }),
  ToggleOneLayerMode: action({
    available: () => {
      const slice = state().slice;
      return slice.status === "done" && !!slice.toolpaths;
    },
    run: () => toggleOneLayer(),
  }),
  SwitchView: action({
    available: (event) =>
      event.target === document.body && !event.shiftKey && (path() === "/prepare" || path() === "/preview"),
    run: () => host().navigate!(path() === "/preview" ? "/prepare" : "/preview"),
  }),
};
