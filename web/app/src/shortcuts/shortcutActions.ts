import { arrange } from "../state/arrange";
import { slicePlate } from "../state/actions";
import { flushEmbossText } from "../state/embossController";
import { canExportSlicedFile, exportSlicedFile } from "../state/exports";
import {
  canCopySelection,
  canPasteSelection,
  copySelection,
  cutSelection,
  pasteSelection,
} from "../state/clipboardActions";
import { canCloneObjects, deleteSelection, selectedInstanceKeys } from "../state/clipboard";
import { deleteLayerRangeSelection } from "../state/layerRanges";
import { canSelectAll, getSelectionOrigin, selectAllPlates, selectCurrentPlateAll } from "../state/selection";
import { allRowsLike } from "../state/listSelection";
import { selectRows, selectedRows, visibleRows } from "../sidebar/listClick";
import { autoOrient, changeInstances, deleteAllObjects, rotateInstances, translateInstances } from "../state/plates";
import { toggleAutoDrop, togglePrintableSelection } from "../state/printable";
import { toggleGcodeWindow, toggleOneLayer } from "../state/previewActions";
import { promptSaveProjectAs, saveProject, saveProjectBlocker } from "../state/saveProject";
import { newProjectWithConfirm } from "../state/projectClose";
import { sliceReadyForPrint } from "../state/sliceCheck";
import { useApp } from "../state/store";
import { canRedo, canUndo, redo, undo } from "../state/undoRedo";
import { instanceEdits } from "../sidebar/instanceEdits";
import { useSupportBrush, type SupportTool } from "../state/supportPainting";
import { useSeamBrush, type SeamTool } from "../state/seamPainting";
import { useFuzzyBrush, type FuzzyTool } from "../state/fuzzyPainting";
import { useColorBrush, type PaintTool } from "../state/colorPainting";
import type { GizmoMode } from "../viewport/gizmos";
import type { ViewPreset } from "../viewport/camera";
import { STEP_CTRL, STEP_SHIFT, type ShortcutContext, type ShortcutMatch } from "./registry";
import type { SliderKey } from "./host";
import type { ImplementedShortcutId } from "./implemented";
import { shortcutHost } from "./host";
import { toggleViewMenu } from "../viewport/viewMenuState";
import { speedDialEnabled } from "../speedDial/storage";

export interface ShortcutAction {
  /** Whether the action can run now; the dispatcher calls preventDefault only when this is true. */
  available: (event: KeyboardEvent, match: ShortcutMatch, context: ShortcutContext) => boolean;
  run: (event: KeyboardEvent, match: ShortcutMatch, context: ShortcutContext) => void | Promise<void>;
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
  GizmoEmboss: "emboss",
  GizmoMeshBoolean: "meshBoolean",
  GizmoFdmSupports: "supportPainting",
  GizmoSeam: "seamPainting",
  GizmoFuzzySkin: "fuzzyPainting",
  GizmoBrimEars: "brimEars",
  GizmoMmuSegmentation: "mmuSegmentation",
  GizmoMeasure: "measure",
  GizmoAssembly: "assemble",
};

const SPEED_DIAL_CONTROL =
  "input, textarea, select, button, a[href], summary, [contenteditable], [role=button], [role=checkbox], [role=combobox], [role=slider], [role=textbox]";

function speedDialFocusKeepsSpace(event: KeyboardEvent) {
  if (document.querySelector("dialog[open]")) return true;
  const active = document.activeElement ?? event.target;
  return active instanceof Element && active.closest(SPEED_DIAL_CONTROL) !== null;
}
const action = (entry: ShortcutAction): ShortcutAction => entry;
const view = (preset: ViewPreset) =>
  action({
    available: () => !!host().setView,
    run: () => host().setView!(preset),
  });
const gizmo = (entry: ImplementedShortcutId) =>
  action({
    available: () => !!host().canGizmo?.(GIZMOS[entry]!),
    run: () => host().toggleGizmo!(GIZMOS[entry]!),
  });

type PaintToolKey = "circle" | "sphere" | "fill" | "gapFill" | "triangle" | "heightRange";

function paintSetter(tool: PaintToolKey): (() => void) | null {
  const mode = host().currentGizmo?.();
  if (mode === "supportPainting" && ["circle", "sphere", "fill", "gapFill"].includes(tool))
    return () => useSupportBrush.setState({ tool: tool as SupportTool });
  if (mode === "seamPainting" && (tool === "circle" || tool === "sphere"))
    return () => useSeamBrush.setState({ tool: tool as SeamTool });
  if (mode === "fuzzyPainting" && tool !== "gapFill" && tool !== "heightRange")
    return () => useFuzzyBrush.setState({ tool: tool as FuzzyTool });
  if (mode === "mmuSegmentation") return () => useColorBrush.setState({ tool: tool as PaintTool });
  return null;
}

const paint = (tool: PaintToolKey) =>
  action({
    available: () => paintSetter(tool) !== null,
    run: () => paintSetter(tool)?.(),
  });

const selectedIndex = () => {
  const current = state();
  return current.scene?.objects.findIndex(({ id }) => id === current.selectedObject) ?? -1;
};

const selectedKeys = () => selectedInstanceKeys(state());
const canMoveSelection = () => {
  const current = state();
  return (
    !!current.plater &&
    !current.loadingFile &&
    !current.arranging &&
    current.slice.status !== "slicing" &&
    selectedKeys().length > 0
  );
};

const MOVE_DIRECTIONS: Partial<Record<ImplementedShortcutId, [number, number, number]>> = {
  MoveSelectionLeft: [-1, 0, 0],
  MoveSelectionRight: [1, 0, 0],
  MoveSelectionUp: [0, 1, 0],
  MoveSelectionDown: [0, -1, 0],
};
const moveAction = (entry: ImplementedShortcutId) =>
  action({
    available: (_event, match) => canMoveSelection() && (!(match.stepModifiers & STEP_CTRL) || !!host().cameraAxes),
    run: (_event, match) => {
      const keys = selectedKeys();
      if (!keys.length) return;
      const direction = MOVE_DIRECTIONS[entry]!;
      const slow = (match.stepModifiers & STEP_SHIFT) !== 0;
      const cameraSpace = (match.stepModifiers & STEP_CTRL) !== 0;
      let vector: [number, number, number] = [...direction];
      if (cameraSpace) {
        const axes = host().cameraAxes!();
        const axis = direction[0] !== 0 ? axes.right : axes.up;
        const sign = direction[0] !== 0 ? direction[0] : direction[1];
        vector = [axis[0] * sign, axis[1] * sign, 0];
      }
      const multiplier = slow ? 1 : 10;
      void translateInstances(keys, [vector[0] * multiplier, vector[1] * multiplier, 0], "world");
    },
  });

const rotateAction = (angle: number) =>
  action({
    available: () => canMoveSelection(),
    run: () => {
      const keys = selectedKeys();
      if (keys.length) void rotateInstances(keys, [0, 0, angle]);
    },
  });

const SLIDER_KEYS: Record<string, SliderKey> = {
  LayerSliderUp: "ArrowUp",
  LayerSliderDown: "ArrowDown",
  MovesSliderLeft: "ArrowLeft",
  MovesSliderRight: "ArrowRight",
  MovesSliderStart: "Home",
  MovesSliderEnd: "End",
};
const sliderAction = (entry: ImplementedShortcutId) =>
  action({
    available: () => {
      const slice = state().slice;
      return slice.status === "done" && !!slice.toolpaths && !!host().moveSlider;
    },
    run: (_event, match) => host().moveSlider!(SLIDER_KEYS[entry]!, match.stepModifiers ? 5 : 1),
  });

export const SHORTCUT_ACTIONS: Record<ImplementedShortcutId, ShortcutAction> = {
  Preferences: action({
    available: () => !!host().openPreferences,
    run: () => host().openPreferences!(),
  }),
  SpeedDial: action({
    available: (event) => !!host().openSpeedDial && speedDialEnabled() && !speedDialFocusKeepsSpace(event),
    run: () => host().openSpeedDial!(),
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
      void flushEmbossText().then(() => {
        void slicePlate();
        host().navigate!("/preview");
      });
    },
  }),
  ExportSlicedFile: action({
    available: () => canExportSlicedFile(state(), false),
    run: () => void exportSlicedFile(false),
  }),
  Search: action({
    available: () => path() !== "/preview" && path() !== "/devices",
    run: () => {
      window.dispatchEvent(new Event("ares:open-settings-search"));
    },
  }),
  KeyboardShortcuts: action({
    available: () => !!host().openShortcuts,
    run: (_event, _match, context) => {
      const activeGizmo = host().currentGizmo?.();
      const page =
        activeGizmo && ["supportPainting", "seamPainting", "fuzzyPainting", "mmuSegmentation"].includes(activeGizmo)
          ? "Painting"
          : context;
      host().openShortcuts!(page);
    },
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
    available: () => canCopySelection() && !pageTextSelected(),
    run: () => void cutSelection(),
  }),
  Copy: action({
    available: () => canCopySelection() && !pageTextSelected(),
    run: () => void copySelection(),
  }),
  Paste: action({
    available: () => canPasteSelection(),
    run: () => void pasteSelection(),
  }),
  SelectAll: action({
    available: () => canSelectAll(),
    run: () => {
      if (getSelectionOrigin() === "list") {
        const list = document.querySelector('[data-testid="object-list"]');
        if (list) {
          selectRows(allRowsLike(visibleRows(list), state().scene?.objects.map(({ id }) => id) ?? [], selectedRows()));
          return;
        }
      }
      selectCurrentPlateAll();
    },
  }),
  SelectAllPlates: action({
    available: () => !!state().scene?.objects.length,
    run: () => selectAllPlates(),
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
  ShowLabels: action({ available: () => host().isPrepare?.() === true, run: () => toggleViewMenu("labels") }),
  ShowWireframe: action({
    available: () => host().isPrepare?.() === true,
    run: () => toggleViewMenu("wireframe"),
  }),
  GizmoMove: gizmo("GizmoMove"),
  GizmoRotate: gizmo("GizmoRotate"),
  GizmoScale: gizmo("GizmoScale"),
  GizmoFlatten: gizmo("GizmoFlatten"),
  GizmoCut: gizmo("GizmoCut"),
  GizmoEmboss: gizmo("GizmoEmboss"),
  GizmoMeshBoolean: gizmo("GizmoMeshBoolean"),
  GizmoFdmSupports: gizmo("GizmoFdmSupports"),
  GizmoSeam: gizmo("GizmoSeam"),
  GizmoFuzzySkin: gizmo("GizmoFuzzySkin"),
  GizmoBrimEars: gizmo("GizmoBrimEars"),
  GizmoMeasure: gizmo("GizmoMeasure"),
  GizmoAssembly: gizmo("GizmoAssembly"),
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
    run: () => {
      const target = path() === "/preview" ? "/prepare" : "/preview";
      void flushEmbossText().then(() => host().navigate!(target));
    },
  }),
  DeleteSelected: action({
    available: () =>
      state().layerRangeSelection !== null || (selectedIndex() >= 0 && state().slice.status !== "slicing"),
    run: () => {
      if (state().layerRangeSelection !== null) void deleteLayerRangeSelection();
      else void deleteSelection();
    },
  }),
  AddInstance: action({
    available: () => {
      const current = state();
      const index = selectedIndex();
      return index >= 0 && current.slice.status !== "slicing" && !!instanceEdits(current.scene!.objects[index]).add;
    },
    run: () => void changeInstances(selectedIndex(), true),
  }),
  RemoveInstance: action({
    available: () => {
      const current = state();
      const index = selectedIndex();
      return index >= 0 && current.slice.status !== "slicing" && !!instanceEdits(current.scene!.objects[index]).remove;
    },
    run: () => void changeInstances(selectedIndex(), false),
  }),
  GoToLayer: action({
    available: () => !!host().openGoToLayer,
    run: () => host().openGoToLayer!(),
  }),
  LayerSliderUp: sliderAction("LayerSliderUp"),
  LayerSliderDown: sliderAction("LayerSliderDown"),
  MovesSliderLeft: sliderAction("MovesSliderLeft"),
  MovesSliderRight: sliderAction("MovesSliderRight"),
  MovesSliderStart: sliderAction("MovesSliderStart"),
  MovesSliderEnd: sliderAction("MovesSliderEnd"),
  PaintToolCircle: paint("circle"),
  PaintToolSphere: paint("sphere"),
  PaintToolFill: paint("fill"),
  PaintToolGapFill: paint("gapFill"),
  PaintToolTriangle: paint("triangle"),
  PaintToolHeightRange: paint("heightRange"),
  MoveSelectionLeft: moveAction("MoveSelectionLeft"),
  MoveSelectionRight: moveAction("MoveSelectionRight"),
  MoveSelectionUp: moveAction("MoveSelectionUp"),
  MoveSelectionDown: moveAction("MoveSelectionDown"),
  RotateSelectionLeft: rotateAction(Math.PI / 4),
  RotateSelectionRight: rotateAction(-Math.PI / 4),
  SaveProject: action({
    available: () => saveProjectBlocker(state()) === undefined && state().projectDirty,
    run: () => void saveProject(),
  }),
  SaveProjectAs: action({
    available: () => saveProjectBlocker(state()) === undefined,
    run: () => void promptSaveProjectAs(),
  }),
  GizmoMmuSegmentation: gizmo("GizmoMmuSegmentation"),
  ToggleAutoDrop: action({
    available: () => selectedIndex() >= 0 && state().slice.status !== "slicing",
    run: () => {
      const index = selectedIndex();
      if (index >= 0) void toggleAutoDrop([index]);
    },
  }),
  ViewPlate: action({
    available: () => !!host().viewPlate,
    run: () => host().viewPlate!(),
  }),
  PrintPlate: action({
    available: () => {
      const slice = state().slice;
      return slice.status === "done" && sliceReadyForPrint(slice.gcodeCheckResult) && !!host().sendToPrinter;
    },
    run: () => host().sendToPrinter!(),
  }),
  NewProject: action({
    available: () => state().slice.status !== "slicing",
    run: () => {
      void newProjectWithConfirm().then((proceed) => {
        if (proceed) void host().navigate!("/prepare");
      });
    },
  }),
  CollapseSidebar: action({
    available: () => !!host().toggleSidebar && (path() === "/prepare" || path() === "/preview"),
    run: () => host().toggleSidebar!(),
  }),
  GoToPrepare: action({
    available: () => !!host().navigate,
    run: () => host().navigate!("/prepare"),
  }),
  GoToPreview: action({
    available: () => !!host().navigate,
    run: () => host().navigate!("/preview"),
  }),
  GoToDevice: action({
    available: () => !!host().navigate && state().cloud !== null,
    run: () => host().navigate!("/devices"),
  }),
  TabNext: action({
    available: () => !!host().cycleTab,
    run: () => host().cycleTab!(1),
  }),
  TabPrevious: action({
    available: () => !!host().cycleTab,
    run: () => host().cycleTab!(-1),
  }),
};
