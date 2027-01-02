import type { MovesView, Scene, Toolpaths, ViewColors } from "@ares-slicer/wasm";
import { type ReactNode, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ToolpathFilter } from "./toolpathMesh";
import { activateEmboss } from "../state/embossText";
import { embossController, flushEmbossText, setEmbossOpener } from "../state/embossController";
import { gizmoActivable } from "../state/gizmoAvailability";
import { setSvgOpener, svgController } from "../state/svgController";
import { selectObject } from "../state/actions";
import { deselectAll, selectTargets } from "../state/selection";
import { setSelectionMode } from "../state/selectionMode";
import { objectInstanceKeys } from "../state/clipboard";
import {
  autoOrient,
  deletePlate,
  layOnFaceInstance,
  lockPlate,
  movePlate,
  nextPlateImexMode,
  selectPlate,
  setPlateImexMode,
} from "../state/plates";
import { arrange } from "../state/arrange";
import { isDual } from "../state/extruders";
import { openPlateGroupingDialog } from "../state/plateGrouping";
import { openPlateSequences } from "../state/plateSequences";
import type { PlateIconAction } from "./plateIcons";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import { usePlateImexModes } from "../state/plateImex";
import { showToolError } from "../state/toolError";
import { CloneDialog } from "../sidebar/CloneDialog";
import { CopiesDialog } from "../sidebar/CopiesDialog";
import { ObjectMenu } from "../sidebar/ObjectMenu";
import { ImexFilamentPicker } from "./ImexFilamentPicker";
import { PlateImexModeMenu } from "./PlateImexModeMenu";
import { DefaultMenu } from "../sidebar/DefaultMenu";
import { chooseFilamentTarget, filamentPalette, setTargets } from "../state/filamentAssignment";
import { canvasHit, canvasSelection, canvasTargets, clickCanvas } from "../state/canvasClick";
import { bedExcludeAreas, bedFromSettings } from "./bedShape";
import { useBedAssets } from "./useBedAssets";
import type { ViewPreset, ZoomTarget } from "./camera";
import type { GizmoMode } from "./gizmos";
import { instanceEditHandlers } from "./objectEditHandlers";
import { AssemblyGizmoBar, PlaterToolbar } from "./PlaterToolbar";
import { MeasureTool } from "./measure/MeasureTool";
import { AssemblyTool } from "./measure/AssemblyTool";
import { ColorPaintingPanel } from "./ColorPaintingPanel";
import { AssemblyControl, clampRatio } from "./AssemblyControl";
import { AssemblyFilaments } from "./AssemblyFilaments";
import { AssemblyInfo } from "./AssemblyInfo";
import { currentPlateScene } from "./plateScene";
import { ViewCube } from "./ViewCube";

import { CanvasToolbar } from "./CanvasToolbar";
import type { Viewport } from "./Viewport";
import { useBrimEarsTool } from "./brimEars/useBrimEarsTool";
import { onZoomToSelection } from "./zoomSelection";
import { volumeFrame } from "./meshBoolean/frames";
import {
  closeMeshBoolean,
  openMeshBoolean,
  pickMeshBooleanVolume,
  resetMeshBoolean,
  useMeshBoolean,
} from "./meshBoolean/state";
import { useCenterOfMassMarkers } from "./centerOfMassEffect";
import { useColorPainting } from "./useColorPainting";
import { useCutPlaneOverlay } from "./useCutPlaneOverlay";
import { useSupportPainting } from "./useSupportPainting";
import { registerPlatePictures } from "./plateCapture";
import { registerGizmoRestorer, setOpenGizmo } from "../state/undoRedo";
import { useSimplifyPreview } from "./useSimplifyPreview";
import { registerShortcutHost } from "../shortcuts/host";
import { setSectionNormal, setSectionRatio, useSectionView } from "./sectionViewState";
import { nextSectionToken } from "./sectionToken";
import { useViewMenu } from "./viewMenuState";

import { instancesProbe, viewerProbesEnabled } from "./viewerProbe";
import { themeColors } from "./viewportColors";
import { THUMBNAIL_SIZE } from "./viewportViewSupport";

// Three.js lives in this chunk; requesting it with the entry lets the shell render while it downloads.
const viewportModule = import("./Viewport");

/** One handler per `PartPlate` icon action, checked complete by the compiler. */
const PLATE_ICON_HANDLERS: Record<PlateIconAction, (plate: number) => void> = {
  delete: (plate) => {
    if ((useApp.getState().scene?.plates.length ?? 0) > 1) void deletePlate(plate);
  },
  orient: (plate) => {
    void selectPlate(plate).then(() => autoOrient(true));
  },
  arrange: (plate) => {
    void arrange(plate);
  },
  lock: (plate) => {
    void lockPlate(plate, useApp.getState().scene?.plates[plate]?.locked !== true);
  },
  settings: (plate) => {
    void openPlateSequences(plate).then((input) => useApp.setState({ plateSequencesDialog: input }));
  },
  rename: (plate) => {
    void selectPlate(plate).then(() => {
      const name = useApp.getState().scene?.plates[plate]?.name ?? "";
      useApp.setState({ plateNameDialog: { plate, name } });
    });
  },
  moveFront: (plate) => {
    void movePlate(plate);
  },
  filamentMap: (plate) => {
    void openPlateGroupingDialog(plate);
  },
  imexMode: (plate) => {
    void (async () => {
      selectObject(null);
      await selectPlate(plate);
      const imexModes = useApp.getState().plateImex;
      const stored = imexModes?.plates[plate]?.stored ?? "primary";
      const next = nextPlateImexMode(imexModes?.choices ?? [], stored);
      if (next !== null && next !== stored) await setPlateImexMode(plate, next);
    })();
  },
};

export function ViewportView({
  scene,
  shown,
  toolpaths = null,
  colors = null,
  enabled = null,
  view,
  fit = "plate",
  editable = false,
  children,
}: {
  /** The placed scene (`usePlacedScene`). */
  scene: Scene | null;
  /** Its tab is shown: the canvas, its events and its keys are this view's. */
  shown: boolean;
  toolpaths?: Toolpaths | null;
  /** Per-vertex RGBA of `toolpaths` and its probe (`ViewColors`); `null` keeps `Toolpaths.colors`. */
  colors?: Pick<ViewColors, "colors" | "colorsProbe"> | null;
  /** Enabled segments and option markers of `toolpaths`; the toolpaths stay hidden until the first. */
  enabled?: MovesView | null;
  view?: ToolpathFilter;
  /** Initial framing when the scene loads. */
  fit?: Exclude<ZoomTarget, "bed" | "plates">;
  /** Instances move by drag and the gizmos, with the plater toolbar (Prepare). */
  editable?: boolean;
  children?: ReactNode;
}) {
  const host = useRef<HTMLDivElement>(null);
  const brushWidth = useRef(2);
  const layerHeightControls = useState({ quality: 0.5, radius: 5, keepMin: false });
  const [viewport, setViewport] = useState<Viewport | null>(null);
  useCutPlaneOverlay(viewport);
  const [active, setActive] = useState<ViewPreset | null>("plate");
  // The open gizmo (GLGizmosManager::m_current), none at first.
  const [gizmo, setGizmo] = useState<GizmoMode | null>(null);
  const resetGizmo = useCallback(() => setGizmo(null), []);
  const gizmoRef = useRef<GizmoMode | null>(gizmo);
  const previousGizmoRef = useRef<GizmoMode | null>(null);
  const gizmoOpen = useRef(false);
  const measureOpen = useRef(false);
  const openGizmoRef = useRef<(mode: GizmoMode | null) => Promise<void>>(async () => {});
  const onPick = useCallback(
    (
      target: { object: number; volume: number; instance: number } | null,
      keys: { toggle: boolean; alt: boolean; shift: boolean },
    ) => {
      if (measureOpen.current || gizmoRef.current === "meshBoolean") return;
      const controller =
        gizmoRef.current === "emboss" ? embossController() : gizmoRef.current === "svg" ? svgController() : null;
      if (controller) {
        void controller
          .pick(target ? { objectId: target.object, volumeId: target.volume } : null)
          .then((result) => {
            if (result === "close") {
              gizmoRef.current = null;
              setGizmo(null);
              selectObject(target?.object ?? null);
            } else if (result === "select" && target) {
              chooseFilamentTarget({ object: target.object, volume: target.volume }, "select");
            }
          })
          .catch(showToolError);
        return;
      }
      const state = useApp.getState();
      const current = canvasTargets(state.filamentSelection, state.scene);
      const hit = target ? canvasHit(target, state.scene) : null;
      const next = clickCanvas(current, hit, keys, gizmoRef.current);
      if (next !== current) setTargets(canvasSelection(next), "canvas");
    },
    [],
  );
  const [menu, setMenu] = useState<{
    objectId: number;
    instance?: number;
    volume?: number;
    at: [number, number];
  } | null>(null);
  const [emptyMenu, setEmptyMenu] = useState<[number, number] | null>(null);
  const [imexMenu, setImexMenu] = useState<{ plate: number; at: [number, number] } | null>(null);
  const [imexFilaments, setImexFilaments] = useState<{ plate: number; at: [number, number]; head?: number } | null>(
    null,
  );
  const [copies, setCopies] = useState<number | null>(null);
  const clone = useApp((state) => state.cloneDialog);
  const theme = useApp((state) => state.theme);
  const preferences = useApp((state) => state.preferences);
  const loaded = useApp((state) => state.scene);
  const selection = useApp((state) => state.presetSelection);
  const selected = useApp((state) => state.selectedObject);
  const assembleView = useApp((state) => state.assembleView);
  const assembleSelectionMode = useApp((state) => state.assembleSelectionMode);
  const assembleExplosionRatio = useApp((state) => state.assembleExplosionRatio);
  const selectedInstance = useApp((state) => state.selectedInstance);
  const selectedTargets = useApp((state) => state.filamentSelection);
  const assembleObject = scene?.objects.find(({ id }) => id === selected) ?? null;
  const coordinates = useApp((state) => state.coordinates);
  const layerHeightOverlay = useApp((state) => state.layerHeightOverlay);
  const layerRangeHint = useApp((state) => state.layerRangeHint);
  const gizmoReset = useApp((state) => state.gizmoReset);
  useEffect(() => {
    useApp.setState({ activeGizmo: gizmo });
  }, [gizmo]);
  const [layerHeightOpen, setLayerHeightOpen] = useState(false);
  const currentPlate = useApp((state) => state.currentPlate);
  const plater = useApp((state) => state.plater);
  const printerPanel = useApp((state) => state.printerPanel);
  const dualBbl = isDual(printerPanel);
  const plateImex = useApp((state) => state.plateImex);
  usePlateImexModes(editable);
  const { model: bedModel, texture: bedTexture } = useBedAssets();
  // Selecting a range row or focusing Min/Max calls GLCanvas3D::handle_layers_data_focus_event,
  // which resets all gizmo states (GLCanvas3D.cpp:6250-6256).
  const [seenGizmoReset, setSeenGizmoReset] = useState(gizmoReset);
  if (seenGizmoReset !== gizmoReset) {
    setSeenGizmoReset(gizmoReset);
    setGizmo(null);
  }
  // GLCanvas3D::deselect_all closes the open gizmo (GLCanvas3D.cpp:3063-3071), and so does switching
  // to Preview (gizmos.reset_all_states, Plater.cpp:12789-12793).
  if (
    gizmo &&
    ((assembleView && !["move", "rotate", "mmuSegmentation", "measure", "assemble"].includes(gizmo)) ||
      (assembleView && (gizmo === "measure" || gizmo === "assemble") && Math.abs(assembleExplosionRatio - 1) >= 1e-2) ||
      (selected === null && gizmo !== "measure") ||
      !shown)
  )
    setGizmo(null);
  if (gizmo && ((selected === null && gizmo !== "measure" && gizmo !== "emboss") || !shown)) setGizmo(null);
  // A new scene or slice result resets the camera to the plate view; plater edits keep the
  // session's settings and the camera.
  const frame = plater ? scene?.settings : scene;
  const [framed, setFramed] = useState([frame, toolpaths]);
  if (framed[0] !== frame || framed[1] !== toolpaths) {
    setFramed([frame, toolpaths]);
    setActive("plate");
  }
  const plateCount = scene?.plates.length ?? 0;
  const counted = useRef({ frame, plateCount });

  useEffect(() => {
    let instance: Viewport | null = null;
    let disposed = false;
    void viewportModule.then(({ Viewport: ViewportClass }) => {
      if (disposed) return;
      instance = new ViewportClass(host.current!, themeColors());
      if (editable) {
        instance.onPick = onPick;
        instance.onVolumePick = (object, volume) => {
          if (gizmoRef.current === "meshBoolean") pickMeshBooleanVolume(object, volume);
        };
        instance.onDoublePick = (hit) => {
          if (!hit) return;
          const current = gizmoRef.current;
          if (
            current !== null &&
            current !== "move" &&
            current !== "rotate" &&
            current !== "scale" &&
            current !== "emboss" &&
            current !== "svg"
          )
            return;
          const state = useApp.getState();
          if (!state.plater || !state.scene) return;
          const object = state.scene.objects.findIndex(({ id }) => id === hit.object);
          const volume =
            object >= 0 ? state.scene.objects[object].volumes.findIndex(({ id }) => id === hit.volume) : -1;
          if (object < 0 || volume < 0) return;
          const session = state.plater;
          void (async () => {
            if (await session.textVolumeSettings(object, volume)) {
              chooseFilamentTarget({ object: hit.object, volume: hit.volume }, "select");
              if (gizmoRef.current !== "emboss") await openGizmoRef.current("emboss");
              return;
            }
            if (await session.svgVolumeSettings(object, volume)) {
              chooseFilamentTarget({ object: hit.object, volume: hit.volume }, "select");
              if (gizmoRef.current !== "svg") await openGizmoRef.current("svg");
            }
          })().catch(showToolError);
        };
        // GLCanvas3D.cpp:5532-5539: the plate click selects the plate and deselects objects.
        instance.onPickPlate = (plate) => {
          if (measureOpen.current || gizmoRef.current === "meshBoolean") return;
          selectObject(null);
          void selectPlate(plate);
        };
        instance.onPlateIcon = (plate, action) => PLATE_ICON_HANDLERS[action](plate);
        instance.onPlateIconMenu = (plate, at) => {
          selectObject(null);
          setMenu(null);
          setEmptyMenu(null);
          setImexMenu(null);
          setImexFilaments(null);
          void selectPlate(plate).then(() => setImexMenu({ plate, at }));
        };
        instance.onGhostClick = (ghost, at) => {
          const lanes = useApp.getState().plateImex?.headFilaments[ghost.head] ?? [];
          if (lanes.length < 2) return;
          setMenu(null);
          setEmptyMenu(null);
          setImexMenu(null);
          setImexFilaments({ plate: ghost.plate, at, head: ghost.head });
        };
      }
      // A right click on an object selects it and, while no gizmo is open, shows the object menu at the
      // cursor; elsewhere it deselects (GLCanvas3D::on_mouse RightUp, GLCanvas3D.cpp:5411-5471;
      // Plater::priv::on_right_click, Plater.cpp:14201-14263).
      instance.onContextPick = (hit, at) => {
        if (measureOpen.current) return;
        if (!hit) {
          const wasSelected = useApp.getState().selectedObject !== null;
          selectObject(null);
          setMenu(null);
          if (!wasSelected && !gizmoOpen.current) setEmptyMenu(at);
          else setEmptyMenu(null);
          return;
        }
        setEmptyMenu(null);
        const state = useApp.getState();
        const sceneObject = state.scene?.objects.find(({ id }) => id === hit.object);
        const covering = state.filamentSelection.find(
          (item) =>
            item.object === hit.object &&
            (item.instance === undefined || item.instance === hit.instance) &&
            (item.volume === undefined || item.volume === hit.volume),
        );
        if (covering) {
          setMenu(
            gizmoOpen.current
              ? null
              : {
                  objectId: covering.object,
                  ...(covering.instance === undefined ? {} : { instance: covering.instance }),
                  ...(covering.volume === undefined ? {} : { volume: covering.volume }),
                  at,
                },
          );
          return;
        }
        const modifier = sceneObject?.volumes.find(({ id }) => id === hit.volume)?.type !== "ModelPart";
        const chosen = modifier
          ? { object: hit.object, instance: hit.instance, volume: hit.volume }
          : sceneObject && sceneObject.instances.length > 1
            ? { object: hit.object, instance: hit.instance }
            : { object: hit.object };
        chooseFilamentTarget(chosen, "context");
        setMenu(
          gizmoOpen.current
            ? null
            : {
                objectId: chosen.object,
                ...("instance" in chosen && chosen.instance !== undefined ? { instance: chosen.instance } : {}),
                ...("volume" in chosen && chosen.volume !== undefined ? { volume: chosen.volume } : {}),
                at,
              },
        );
      };
      instance.onOrbit = () => setActive(null);
      void slicer.prepareViewerTextures(instance.maxTextureSize, { probes: viewerProbesEnabled() });
      setViewport(instance);
    });
    return () => {
      disposed = true;
      instance?.dispose();
    };
  }, [editable, onPick]);

  const openGizmo = useCallback(async (mode: GizmoMode | null) => {
    const current = gizmoRef.current;
    if (mode === "emboss" && current !== "emboss") {
      if (current === "svg") await flushEmbossText();
      const state = useApp.getState();
      if (!state.plater) return;
      try {
        const target = await activateEmboss(state.plater);
        if (!target) return;
        gizmoRef.current = "emboss";
        setGizmo("emboss");
      } catch (failure) {
        showToolError(failure);
      }
      return;
    }
    if ((current === "emboss" || current === "svg") && mode !== current) await flushEmbossText();
    gizmoRef.current = mode;
    setGizmo(mode);
  }, []);
  const handleGizmo = useCallback((mode: GizmoMode | null) => void openGizmo(mode), [openGizmo]);
  useEffect(() => {
    openGizmoRef.current = openGizmo;
  });
  useEffect(() => {
    if (!editable || !shown) return;
    setEmbossOpener(() => void openGizmoRef.current("emboss"));
    setSvgOpener(() => void openGizmoRef.current("svg"));
    return () => {
      setEmbossOpener(null);
      setSvgOpener(null);
    };
  }, [editable, shown]);

  useEffect(() => {
    viewport?.setLayerEditing(editable && shown && layerHeightOpen);
  }, [viewport, editable, shown, layerHeightOpen]);

  // set_current_panel binds the shown canvas's events and unbinds the hidden one's
  // (GLCanvas3D::bind_event_handlers / unbind_event_handlers, Plater.cpp:12740-12787).
  useEffect(() => {
    if (!viewport || !shown) return;
    const instance = viewport;
    const canGizmo = (mode: GizmoMode) => gizmoActivable(useApp.getState(), mode);
    return registerShortcutHost({
      isPrepare: () => editable,
      zoomBy: (delta) => instance.zoomBy(delta),
      cameraAxes: () => instance.cameraAxes(),
      viewPlate: () => {
        instance.viewPlate();
        setActive("plate");
      },
      setView: (preset) => {
        instance.setView(preset);
        if (preset === "plate") instance.zoomTo("bed");
        setActive(preset);
      },
      toggleGizmo: (mode) => {
        if (canGizmo(mode)) void openGizmoRef.current(gizmoRef.current === mode ? null : mode);
      },
      canGizmo,
      currentGizmo: () => gizmoRef.current,
    });
  }, [viewport, shown, editable]);

  // `theme` switches the CSS variables that themeColors() reads.
  // oxlint-disable-next-line react/exhaustive-effect-dependencies
  useEffect(() => viewport?.setColors(themeColors()), [viewport, theme]);
  useEffect(() => viewport?.setPreferences(preferences), [viewport, preferences]);
  useEffect(() => viewport?.setPreview(!editable), [viewport, editable]);
  useEffect(() => {
    viewport?.setAssembleRatio(assembleExplosionRatio);
    viewport?.setAssemblyView(assembleView);
    if (assembleView) setSelectionMode(assembleSelectionMode === "part" ? "volume" : "instance");
  }, [viewport, assembleView, assembleSelectionMode, assembleExplosionRatio]);
  useEffect(() => {
    if (!assembleView || !editable) return;
    const container = host.current;
    if (!container) return;
    const onWheel = (event: WheelEvent) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      event.stopPropagation();
      const step = event.deltaY < 0 ? 0.01 : -0.01;
      useApp.setState((state) => ({ assembleExplosionRatio: clampRatio(state.assembleExplosionRatio + step) }));
    };
    container.addEventListener("wheel", onWheel, { passive: false, capture: true });
    return () => container.removeEventListener("wheel", onWheel, { capture: true });
  }, [assembleView, editable]);
  useEffect(() => {
    if (!viewport) return;
    viewport.setOnPickTarget(
      editable && assembleView && scene
        ? (target, event) => {
            if (!target) {
              if (!event.ctrlKey) deselectAll();
              return;
            }
            const object = scene.objects.find(({ id }) => id === target.object);
            if (!object) return;
            const volume = object.volumes.find(({ id }) => id === target.volume);
            const part = (assembleSelectionMode === "part") !== event.altKey;
            const nextTarget =
              part && volume ? { object: object.id, volume: volume.id, instance: 0 } : { object: object.id };
            const current = useApp.getState().filamentSelection;
            const key = (item: (typeof current)[number]) => `${item.object}:${item.volume ?? "*"}`;
            if (event.ctrlKey) {
              const exists = current.some((item) => key(item) === key(nextTarget));
              const next = exists ? current.filter((item) => key(item) !== key(nextTarget)) : [...current, nextTarget];
              if (next.length === 0) deselectAll();
              else selectTargets(next, nextTarget);
            } else {
              selectTargets([nextTarget], nextTarget);
            }
          }
        : undefined,
    );
    return () => {
      viewport.setOnPickTarget(undefined);
    };
  }, [viewport, editable, assembleView, assembleSelectionMode, scene]);
  useEffect(() => {
    if (assembleView && (!scene || scene.objects.length === 0))
      useApp.setState({ assembleView: false, assembleExplosionRatio: 1 });
  }, [assembleView, scene]);
  useEffect(() => {
    if (!shown) return;
    return registerGizmoRestorer((next) => {
      if (next === "meshBoolean") {
        if (gizmoRef.current !== null) {
          gizmoRef.current = null;
          setGizmo(null);
        }
        return false;
      }
      const target = next as GizmoMode | null;
      if (target === gizmoRef.current) return false;
      gizmoRef.current = target;
      setGizmo(target);
      return true;
    });
  }, [shown]);
  useLayoutEffect(() => {
    gizmoRef.current = gizmo;
  }, [gizmo]);
  useEffect(() => {
    if (!shown) return;
    setOpenGizmo(gizmo, previousGizmoRef.current);
    previousGizmoRef.current = gizmo;
  }, [gizmo, shown]);
  const paintChannel =
    gizmo === "supportPainting"
      ? "support"
      : gizmo === "seamPainting"
        ? "seam"
        : gizmo === "fuzzyPainting"
          ? "fuzzy"
          : "color";
  const painting = gizmo === "mmuSegmentation" || paintChannel !== "color" || gizmo === "supportPainting";
  useColorPainting(viewport, scene, painting, paintChannel);
  useBrimEarsTool(viewport, editable && gizmo === "brimEars", selected, selectedInstance, resetGizmo);
  const meshBoolean = useMeshBoolean();
  useEffect(() => {
    if (gizmo !== "meshBoolean" || plater === null) {
      closeMeshBoolean();
      return;
    }
    if (selected !== null) openMeshBoolean(selected);
    else resetMeshBoolean();
  }, [gizmo, selected, plater]);
  useEffect(() => {
    if (!viewport) return;
    if (gizmo !== "meshBoolean" || !scene || meshBoolean.objectId === null) {
      viewport.setMeshBooleanFrames(null);
      return;
    }
    const instance = selectedInstance ?? 0;
    const source = volumeFrame(scene, meshBoolean.objectId, meshBoolean.source ?? -1, instance);
    const tool = volumeFrame(scene, meshBoolean.objectId, meshBoolean.tool ?? -1, instance);
    viewport.setMeshBooleanFrames([
      ...(source ? [{ ...source, color: 0xffffff }] : []),
      ...(tool ? [{ ...tool, color: 0x009688 }] : []),
    ]);
  }, [viewport, gizmo, scene, selectedInstance, meshBoolean.objectId, meshBoolean.source, meshBoolean.tool]);
  useCenterOfMassMarkers(viewport, editable, shown, toolpaths);
  // Esc closes an open tool before the selection (GLGizmosManager::on_key, GLGizmosManager.cpp:901-910).
  useEffect(() => {
    if (!shown || !gizmo || gizmo === "measure" || gizmo === "assemble") return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || document.querySelector("dialog[open]")) return;
      if (document.querySelector('[role="menu"]:popover-open, [role="menu"]:not([popover])')) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (gizmo === "emboss" || gizmo === "svg") void openGizmoRef.current(null);
      else setGizmo(null);
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => window.removeEventListener("keydown", onKey, { capture: true });
  }, [shown, gizmo]);
  useSupportPainting(viewport, scene, gizmo === "supportPainting");
  useEffect(() => {
    if (!viewport || !editable) return;
    registerPlatePictures(viewport);
    return () => registerPlatePictures(null);
  }, [viewport, editable]);

  // The Preview canvas draws the current plate only (GLCanvas3D::_render: `only_current` off the View3D canvas).
  const previewScene = useSimplifyPreview(viewport, scene, editable);
  const drawn = useMemo(
    () => (editable || !previewScene ? previewScene : currentPlateScene(previewScene, currentPlate)),
    [editable, previewScene, currentPlate],
  );
  useEffect(() => {
    const origins = scene?.plates.map(({ origin }): [number, number] => origin ?? [0, 0]);
    const shape = bedFromSettings(scene?.settings ?? null);
    const options = {
      names: scene?.plates.map((plate) => plate.name ?? ""),
      excludeAreas: bedExcludeAreas(scene?.settings ?? null),
      imex:
        editable && plateImex?.isImex
          ? { theme: plateImex.vizTheme, plates: plateImex.plates.map((plate) => plate.zones) }
          : undefined,
    };
    if (!origins?.length) viewport?.setBed(shape, [[0, 0]], 0, options);
    else if (editable) viewport?.setBed(shape, origins, currentPlate, options);
    else viewport?.setBed(shape, [origins[currentPlate]], 0, options);
  }, [viewport, scene, currentPlate, editable, plateImex]);
  useEffect(() => {
    viewport?.setBedModel(bedModel);
  }, [viewport, bedModel]);
  useEffect(() => {
    viewport?.setBedTexture(bedTexture);
  }, [viewport, bedTexture]);
  useEffect(() => {
    if (!viewport || !editable || !scene) {
      viewport?.setPlateIcons(null);
      return;
    }
    viewport.setPlateIcons({
      shape: bedFromSettings(scene.settings ?? null),
      origins: scene.plates.map(({ origin }) => origin ?? [0, 0]),
      names: scene.plates.map(({ name }) => name ?? ""),
      locked: scene.plates.map(({ locked }) => locked === true),
      changed: scene.plates.map(({ hasPlateSettings }) => hasPlateSettings === true),
      imex: scene.plates.map(
        (_, index) =>
          plateImex?.plates[index] ?? {
            stored: "primary",
            effective: "primary",
            kind: "primary",
            conflict: false,
          },
      ),
      showImex: plateImex?.isImex === true,
      current: currentPlate,
      dualBbl,
      dark: theme === "dark",
    });
  }, [viewport, editable, scene, currentPlate, dualBbl, theme, plateImex]);
  useEffect(() => {
    viewport?.setScene(
      drawn,
      filamentPalette(selection, scene?.settings ?? loaded?.settings ?? null, loaded?.filamentSlots),
    );
  }, [viewport, drawn, loaded, selection, scene?.settings]);
  useEffect(() => {
    viewport?.setImexGhosts(editable && plateImex?.isImex ? plateImex.plates.map((plate) => plate.ghosts) : null);
  }, [viewport, editable, plateImex]);
  useEffect(() => {
    const index = scene?.objects.findIndex(({ id }) => id === selected) ?? -1;
    const instance = index >= 0 ? scene!.objects[index].instances[0] : undefined;
    if (
      !viewport ||
      !editable ||
      !plater ||
      gizmo !== "flatten" ||
      !instance ||
      scene!.objects[index].instances.length !== 1
    ) {
      viewport?.setFlattenPlanes([], [], undefined);
      return;
    }
    let cancelled = false;
    void plater
      .layOnFacePlanes(index, 0)
      .then((planes) => {
        if (cancelled) return;
        viewport.setFlattenPlanes(
          planes,
          instance.matrix,
          (plane) => void layOnFaceInstance({ object: index, instance: 0 }, plane.normal),
        );
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      viewport.setFlattenPlanes([], [], undefined);
    };
  }, [viewport, scene, selected, editable, plater, gizmo]);
  // Plater::priv::update_plate_thumbnails: the View3D canvas renders every plate for the Preview's
  // plate toolbar (GLCanvas3D::_update_imgui_select_plate_toolbar) after the effects above redraw
  // the scene: filaments, the current plate and `theme` change its colours.
  useEffect(() => {
    if (!viewport || !editable) return;
    useApp.setState({
      plateThumbnails: (scene?.plates.length ?? 0) > 1 ? viewport.plateThumbnails(THUMBNAIL_SIZE) : [],
    });
    // oxlint-disable-next-line react/exhaustive-effect-dependencies
  }, [viewport, editable, scene, loaded, selection, currentPlate, theme]);

  // A press on an instance selects it (GLCanvas3D::on_mouse LeftDown) and drags it; the release
  // commits the drag after its undo snapshot (GLCanvas3D::do_move / do_rotate / do_scale).
  useEffect(() => {
    if (!viewport) return;
    const select = (object: number) => {
      const id = useApp.getState().scene?.objects[object]?.id;
      if (id !== undefined && useApp.getState().selectedObject !== id) selectObject(id);
    };
    viewport.setEditHandlers(
      editable && plater && gizmo !== "measure" && gizmo !== "assemble" ? instanceEditHandlers(select) : undefined,
      gizmo,
    );
  }, [viewport, editable, plater, gizmo]);
  useLayoutEffect(() => {
    gizmoOpen.current = gizmo !== null;
    measureOpen.current = gizmo === "measure" || gizmo === "assemble";
  }, [gizmo]);
  const copiesIndex = loaded?.objects.findIndex(({ id }) => id === copies) ?? -1;
  const cloneIndices = clone ?? [];
  useEffect(
    () =>
      viewport?.setSelected(
        selected,
        editable && shown ? (layerHeightOverlay ?? null) : null,
        selectedInstance,
        coordinates,
        selectedTargets,
      ),
    [viewport, selected, selectedInstance, coordinates, layerHeightOverlay, editable, shown, selectedTargets],
  );
  // The Preview canvas (not editable) compiles the toolpath programs on mount, before a result arrives.
  useEffect(() => {
    if (!viewport) return;
    viewport.setLayerRangeHint(layerRangeHint, layerRangeHint?.object ?? null, selectedInstance);
  }, [viewport, layerRangeHint, selectedInstance]);
  useEffect(() => {
    if (viewport && !editable) viewport.compileToolpathPrograms();
  }, [viewport, editable]);
  // A layout effect: a result is set before its first enabled view below.
  useLayoutEffect(() => viewport?.setToolpaths(toolpaths), [viewport, toolpaths]);
  // `GLVolume::SinkingContours::update`: core decides which parts sink; keep the old line until the answer.
  useEffect(() => {
    if (!viewport || !editable || !plater || !scene) {
      viewport?.setSinkingContours(null);
      return;
    }
    let live = true;
    void plater
      .sinkingContours()
      .then((contours) => {
        if (live) viewport.setSinkingContours(contours);
      })
      .catch((reason: unknown) => {
        if (live) showToolError(reason);
      });
    return () => {
      live = false;
    };
  }, [viewport, editable, plater, scene]);

  // A new scene or slice result is re-framed: Prepare the plate, Preview the print.
  useEffect(() => {
    if (!viewport) return;
    viewport.setModelsVisible(!toolpaths);
    viewport.setView("plate");
    viewport.zoomTo(frame ? fit : "plate");
  }, [viewport, frame, toolpaths, fit]);
  // An added plate frames every plate (Plater::priv::on_action_add_plate, REQUIRES_ZOOM_TO_ALL_PLATE).
  useEffect(() => {
    if (viewport && counted.current.frame === frame && plateCount > counted.current.plateCount)
      viewport.zoomTo("plates");
    counted.current = { frame, plateCount };
  }, [viewport, frame, plateCount]);
  // Layout effects: the commit that shows a preview state already has its draw queued.
  useLayoutEffect(() => {
    if (view) viewport?.setPreviewView(view);
  }, [viewport, view]);
  useLayoutEffect(() => {
    if (colors) viewport?.setToolpathColors(colors.colors, colors.colorsProbe);
  }, [viewport, colors]);
  useLayoutEffect(() => {
    if (!enabled || !toolpaths) return;
    viewport?.setEnabled(enabled.segments, enabled.options, toolpaths.vertexCount);
    viewport?.setToolMarker(toolpaths, enabled.marker?.vertex ?? null);
  }, [viewport, enabled, toolpaths]);
  // After the layout effects above, so the shown tab draws its commit once.
  useLayoutEffect(() => {
    if (!viewport || !shown) return;
    viewport.attach();
    return () => viewport.detach();
  }, [viewport, shown]);

  const sectionRatio = useSectionView((state) => state.ratio);
  const sectionNormal = useSectionView((state) => state.normal);
  useEffect(() => {
    if (!viewport) return;
    viewport.section.setWheelHandler((delta) => setSectionRatio(useSectionView.getState().ratio + delta));
    return () => {
      viewport.section.setWheelHandler(undefined);
    };
  }, [viewport]);
  useEffect(() => {
    if (!viewport || !editable) return;
    if (!scene) return;
    if (sectionRatio === 0) {
      viewport.section.setPlane(null);
      viewport.section.setCaps(null);
      viewport.render();
      return;
    }
    let normal = sectionNormal;
    if (!normal) {
      const forward = viewport.section.cameraForward();
      normal = [-forward[0], -forward[1], -forward[2]];
      setSectionNormal(normal);
      return;
    }
    const token = nextSectionToken();
    let cancelled = false;
    void (async () => {
      if (!plater) return;
      const output = await plater.sectionCaps(normal, sectionRatio, token);
      if (cancelled) return;
      if (!output || output.length === 0) {
        viewport.section.setPlane(null);
        viewport.section.setCaps(null);
        viewport.render();
        return;
      }
      const offset = output[0];
      viewport.section.setPlane({ normal, offset });
      viewport.section.setCaps(output.length >= 10 ? output.subarray(1) : null);
      viewport.render();
    })().catch((reason: unknown) => {
      if (!cancelled) showToolError(reason);
    });
    return () => {
      cancelled = true;
    };
  }, [viewport, editable, sectionRatio, sectionNormal, plater, scene]);

  const viewMenu = useViewMenu();
  useEffect(() => {
    viewport?.setOutline(viewMenu.outline);
  }, [viewport, viewMenu.outline]);
  const overhangNormalZ = scene?.supportNormalZ ?? loaded?.supportNormalZ ?? 0;
  useEffect(() => {
    if (editable) viewport?.setOverhang(viewMenu.overhang, overhangNormalZ);
  }, [viewport, viewMenu.overhang, editable, overhangNormalZ]);
  useEffect(() => {
    if (editable) viewport?.setShowWireframe(viewMenu.wireframe);
  }, [viewport, viewMenu.wireframe, editable]);
  const paintingGizmo =
    gizmo === "mmuSegmentation" || gizmo === "supportPainting" || gizmo === "seamPainting" || gizmo === "fuzzyPainting";
  useEffect(() => {
    if (editable) viewport?.setXray(viewMenu.xray && layerHeightOverlay === undefined && !paintingGizmo);
  }, [viewport, viewMenu.xray, editable, layerHeightOverlay, paintingGizmo]);
  useEffect(() => {
    if (editable) viewport?.setObjectLabels(viewMenu.labels && shown);
  }, [viewport, viewMenu.labels, editable, shown]);
  useEffect(() => {
    viewport?.setViewEffects({
      axes: viewMenu.axes,
      gridlines: viewMenu.gridlines,
    });
  }, [viewport, viewMenu.axes, viewMenu.gridlines]);
  const instances = useMemo(() => instancesProbe(scene), [scene]);
  const paintStamps = useMemo(
    () =>
      viewerProbesEnabled()
        ? JSON.stringify(scene?.objects.map((object) => object.volumes.map((volume) => volume.paintTimestamps)))
        : undefined,
    [scene],
  );
  useEffect(() => {
    if (!viewport) return;
    return onZoomToSelection(() => {
      if (editable) viewport.zoomToSelection();
    });
  }, [viewport, editable]);

  return (
    <div
      className="viewport"
      data-instances={instances}
      data-paint={paintStamps}
      data-selection={viewerProbesEnabled() ? JSON.stringify(selectedTargets) : undefined}
    >
      <div className="viewport-canvas" ref={host} data-testid="viewport" />
      {viewMenu.navigator && (
        <ViewCube
          viewport={viewport}
          active={active}
          onView={(preset) => {
            viewport?.setView(preset);
            setActive(preset);
          }}
        />
      )}
      <CanvasToolbar viewport={viewport} canvas={editable ? (assembleView ? "assembly" : "prepare") : "preview"} />
      {editable && assembleView && (
        <AssemblyFilaments>
          <AssemblyGizmoBar gizmo={gizmo} onGizmo={setGizmo} />
        </AssemblyFilaments>
      )}
      {editable && assembleView && <AssemblyInfo key={viewport ? "ready" : "pending"} viewport={viewport} />}
      {editable && plater && !assembleView && (
        <PlaterToolbar
          gizmo={gizmo}
          viewport={viewport}
          onGizmo={handleGizmo}
          brushWidth={brushWidth}
          layerHeightControls={layerHeightControls}
          onLayerHeightOpenChange={setLayerHeightOpen}
          assembleView={assembleView}
          onAssembleView={(on) => useApp.setState({ assembleView: on })}
        />
      )}
      {editable && assembleView && gizmo === "measure" && scene && (
        <MeasureTool viewport={viewport} onClose={() => setGizmo(null)} />
      )}
      {editable && assembleView && gizmo === "assemble" && scene && (
        <AssemblyTool viewport={viewport} onClose={() => setGizmo(null)} />
      )}
      {editable && assembleView && gizmo === "mmuSegmentation" && assembleObject && (
        <ColorPaintingPanel key={assembleObject.id} object={assembleObject} onClose={() => setGizmo(null)} />
      )}
      {editable && assembleView && gizmo !== "mmuSegmentation" && <AssemblyControl />}
      {editable && assembleView && (
        <button
          type="button"
          className="button assemble-return"
          onClick={() => {
            setGizmo(null);
            useApp.setState({ assembleView: false, assembleExplosionRatio: 1 });
          }}
        >
          Return
        </button>
      )}
      {emptyMenu && <DefaultMenu position={emptyMenu} onClose={() => setEmptyMenu(null)} />}
      {imexMenu && (
        <PlateImexModeMenu
          plate={imexMenu.plate}
          position={imexMenu.at}
          onClose={() => setImexMenu(null)}
          onFilaments={(plate, at) => setImexFilaments({ plate, at })}
        />
      )}
      {imexFilaments && (
        <ImexFilamentPicker
          plate={imexFilaments.plate}
          head={imexFilaments.head}
          position={imexFilaments.at}
          onClose={() => setImexFilaments(null)}
        />
      )}
      {menu && (
        <ObjectMenu
          objectId={menu.objectId}
          instance={menu.instance}
          volume={menu.volume}
          position={menu.at}
          onClose={() => setMenu(null)}
          onCopies={() => setCopies(menu.objectId)}
          onClone={(index, instance) =>
            useApp.setState({
              cloneDialog: instance === undefined ? objectInstanceKeys(index) : [[index, instance]],
            })
          }
        />
      )}
      {copiesIndex >= 0 && (
        <CopiesDialog
          object={copiesIndex}
          count={loaded!.objects[copiesIndex].instances.length}
          onClose={() => setCopies(null)}
        />
      )}
      {editable && cloneIndices.length > 0 && (
        <CloneDialog objects={cloneIndices} onClose={() => useApp.setState({ cloneDialog: null })} />
      )}
      {children}
    </div>
  );
}
