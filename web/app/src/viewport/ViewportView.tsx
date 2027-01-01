import type { MovesView, Scene, Toolpaths, ViewColors } from "@ares-slicer/wasm";
import { type ReactNode, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ToolpathFilter } from "./toolpathMesh";
import { cutAvailability } from "../state/cutOps";
import { selectObject } from "../state/actions";
import { deselectAll, selectTargets } from "../state/selection";
import { setSelectionMode } from "../state/selectionMode";
import { objectInstanceKeys } from "../state/clipboard";
import { layOnFaceInstance, selectPlate } from "../state/plates";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import { CloneDialog } from "../sidebar/CloneDialog";
import { CopiesDialog } from "../sidebar/CopiesDialog";
import { ObjectMenu } from "../sidebar/ObjectMenu";
import { DefaultMenu } from "../sidebar/DefaultMenu";
import { chooseFilamentTarget, filamentPalette, sameTarget } from "../state/filamentAssignment";
import { bedFromSettings } from "./bedShape";
import type { ViewPreset, ZoomTarget } from "./camera";
import type { GizmoMode } from "./gizmos";
import { instanceEditHandlers } from "./objectEditHandlers";
import { AssemblyGizmoBar, PlaterToolbar, canOpenAssemblyTool } from "./PlaterToolbar";
import { MeasureTool } from "./measure/MeasureTool";
import { AssemblyTool } from "./measure/AssemblyTool";
import { ColorPaintingPanel } from "./ColorPaintingPanel";
import { AssemblyControl, clampRatio } from "./AssemblyControl";
import { AssemblyFilaments } from "./AssemblyFilaments";
import { AssemblyInfo } from "./AssemblyInfo";
import { ViewCube } from "./ViewCube";

import { CanvasToolbar } from "./CanvasToolbar";
import type { Viewport } from "./Viewport";
import { useBrimEarsTool } from "./brimEars/useBrimEarsTool";
import { useCenterOfMassMarkers } from "./centerOfMassEffect";
import { useColorPainting } from "./useColorPainting";
import { useSupportPainting } from "./useSupportPainting";
import { registerPlatePictures } from "./plateCapture";
import { registerGizmoRestorer, setOpenGizmo } from "../state/undoRedo";
import { measureTargets } from "./measure/selection";
import { useSimplifyPreview } from "./useSimplifyPreview";
import { registerShortcutHost } from "../shortcuts/host";
import { showToolError } from "../state/toolError";
import { setSectionNormal, setSectionRatio, useSectionView } from "./sectionViewState";
import { useViewMenu } from "./viewMenuState";

import { instancesProbe, viewerProbesEnabled } from "./viewerProbe";
import { themeColors } from "./viewportColors";
import { THUMBNAIL_SIZE, currentPlateScene } from "./viewportViewSupport";

// Three.js lives in this chunk; requesting it with the entry lets the shell render while it downloads.
const viewportModule = import("./Viewport");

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
  const [active, setActive] = useState<ViewPreset | null>("plate");
  // The open gizmo (GLGizmosManager::m_current), none at first.
  const [gizmo, setGizmo] = useState<GizmoMode | null>(null);
  const resetGizmo = useCallback(() => setGizmo(null), []);
  const gizmoRef = useRef<GizmoMode | null>(gizmo);
  const previousGizmoRef = useRef<GizmoMode | null>(null);
  const gizmoOpen = useRef(false);
  const measureOpen = useRef(false);
  const [menu, setMenu] = useState<{ objectId: number; volume?: number; at: [number, number] } | null>(null);
  const [emptyMenu, setEmptyMenu] = useState<[number, number] | null>(null);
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
  const [layerHeightOpen, setLayerHeightOpen] = useState(false);
  const currentPlate = useApp((state) => state.currentPlate);
  const plater = useApp((state) => state.plater);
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
        instance.onPick = (objectId) => {
          if (!measureOpen.current) selectObject(objectId);
        };
        // GLCanvas3D.cpp:5532-5539: the plate click selects the plate and deselects objects.
        instance.onPickPlate = (plate) => {
          // GLGizmoMeasure.cpp:421-423: a click beside the model stays inside the open tool.
          if (measureOpen.current) return;
          selectObject(null);
          void selectPlate(plate);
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
        const volume = useApp.getState().filamentSelection.some((item) => sameTarget(item, hit))
          ? hit.volume
          : undefined;
        chooseFilamentTarget({ object: hit.object, volume }, "context");
        setMenu(gizmoOpen.current ? null : { objectId: hit.object, volume, at });
      };
      instance.onOrbit = () => setActive(null);
      void slicer.prepareViewerTextures(instance.maxTextureSize, { probes: viewerProbesEnabled() });
      setViewport(instance);
    });
    return () => {
      disposed = true;
      instance?.dispose();
    };
  }, [editable]);

  useEffect(() => {
    viewport?.setLayerEditing(editable && shown && layerHeightOpen);
  }, [viewport, editable, shown, layerHeightOpen]);

  // set_current_panel binds the shown canvas's events and unbinds the hidden one's
  // (GLCanvas3D::bind_event_handlers / unbind_event_handlers, Plater.cpp:12740-12787).
  useEffect(() => {
    if (!viewport || !shown) return;
    const instance = viewport;
    const canGizmo = (mode: GizmoMode) => {
      const state = useApp.getState();
      if (mode === "measure" || mode === "assemble") {
        if (state.assembleView)
          return canOpenAssemblyTool(
            mode,
            measureTargets(state.scene, state.filamentSelection).length,
            state.assembleExplosionRatio,
          );
        return measureTargets(state.scene, state.filamentSelection).length >= (mode === "assemble" ? 2 : 1);
      }
      const object = state.scene?.objects.find(({ id }) => id === state.selectedObject);
      return (
        state.selectedObject !== null &&
        (mode !== "cut" || !!cutAvailability(state.scene, state.selectedObject, state.filamentSelection)) &&
        (mode !== "brimEars" ||
          (object !== undefined &&
            (state.selectedInstance === null
              ? object.instances.length === 1
              : state.selectedInstance >= 0 && state.selectedInstance < object.instances.length)))
      );
    };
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
        if (canGizmo(mode)) setGizmo((open) => (open === mode ? null : mode));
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
      const target = next as GizmoMode | null;
      if (target === gizmoRef.current) return false;
      gizmoRef.current = target;
      setGizmo(target);
      return true;
    });
  }, [shown]);
  useEffect(() => {
    gizmoRef.current = gizmo;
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
  useCenterOfMassMarkers(viewport, editable, shown, toolpaths);
  // Esc closes an open tool before the selection (GLGizmosManager::on_key, GLGizmosManager.cpp:901-910).
  useEffect(() => {
    if (!shown || !gizmo || gizmo === "measure" || gizmo === "assemble") return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || document.querySelector("dialog[open]")) return;
      if (document.querySelector('[role="menu"][aria-label="View menu"]')) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      setGizmo(null);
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
    if (!origins?.length) viewport?.setBed(shape);
    else if (editable) viewport?.setBed(shape, origins, currentPlate);
    else viewport?.setBed(shape, [origins[currentPlate]], 0);
  }, [viewport, scene, currentPlate, editable]);
  useEffect(() => {
    viewport?.setScene(
      drawn,
      filamentPalette(selection, scene?.settings ?? loaded?.settings ?? null, loaded?.filamentSlots),
    );
  }, [viewport, drawn, loaded, selection, scene?.settings]);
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
  const sectionToken = useRef(0);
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
    const token = ++sectionToken.current;
    let cancelled = false;
    void (async () => {
      if (!plater) return;
      const output = await plater.sectionCaps(normal, sectionRatio, token);
      if (cancelled || token !== sectionToken.current) return;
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
    if (editable) viewport?.setViewWireframe(viewMenu.wireframe);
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

  return (
    <div
      className="viewport"
      data-instances={instances}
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
          onFit={(target) => {
            if (target === "plate") {
              viewport?.setView("plate");
              setActive("plate");
            }
            viewport?.zoomTo(target);
          }}
          canFitObjects={scene !== null}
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
          onGizmo={setGizmo}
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
      {menu && (
        <ObjectMenu
          objectId={menu.objectId}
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
