import type { MovesView, Scene, Toolpaths, ViewColors } from "@ares-slicer/wasm";
import { type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { cmdDown, isShortcut } from "../shell/keys";
import type { ToolpathFilter } from "./toolpathMesh";
import { cutAvailability } from "../state/cutOps";
import { selectObject } from "../state/actions";
import { objectInstanceKeys, selectedInstanceKeys } from "../state/clipboard";
import { autoOrient, layOnFaceInstance } from "../state/plates";
import { togglePrintableSelection } from "../state/printable";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import { CloneDialog } from "../sidebar/CloneDialog";
import { CopiesDialog } from "../sidebar/CopiesDialog";
import { ObjectMenu } from "../sidebar/ObjectMenu";
import { chooseFilamentTarget, filamentPalette, sameTarget } from "../state/filamentAssignment";
import { bedFromSettings } from "./bedShape";
import type { ViewPreset, ZoomTarget } from "./camera";
import type { GizmoMode } from "./gizmos";
import { instanceEditHandlers } from "./objectEditHandlers";
import { PlaterToolbar } from "./PlaterToolbar";
import { ViewCube } from "./ViewCube";
import { CanvasToolbar } from "./CanvasToolbar";
import type { Viewport } from "./Viewport";
import { useColorPainting } from "./useColorPainting";
import { registerGizmoRestorer, setOpenGizmo } from "../state/undoRedo";
import { measureTargets } from "./measure/selection";
import {
  sectionPlaneFor,
  sectionSceneBounds,
  setSectionNormal,
  setSectionRatio,
  useSectionView,
} from "./sectionViewState";
import { instancesProbe, viewerProbesEnabled } from "./viewerProbe";
import { themeColors } from "./viewportColors";
import { GIZMO_KEYS, THUMBNAIL_SIZE, VIEW_KEYS, currentPlateScene } from "./viewportViewSupport";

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
  /** Per-vertex RGB of `toolpaths` and its probe (`ViewColors`); `null` keeps `Toolpaths.colors`. */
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
  const gizmoRef = useRef<GizmoMode | null>(gizmo);
  const previousGizmoRef = useRef<GizmoMode | null>(null);
  const gizmoOpen = useRef(false);
  const measureOpen = useRef(false);
  const [menu, setMenu] = useState<{ objectId: number; volume?: number; at: [number, number] } | null>(null);
  const [copies, setCopies] = useState<number | null>(null);
  const clone = useApp((state) => state.cloneDialog);
  const theme = useApp((state) => state.theme);
  const loaded = useApp((state) => state.scene);
  const selection = useApp((state) => state.presetSelection);
  const selected = useApp((state) => state.selectedObject);
  const selectedInstance = useApp((state) => state.selectedInstance);
  const coordinates = useApp((state) => state.coordinates);
  const layerHeightOverlay = useApp((state) => state.layerHeightOverlay);
  const currentPlate = useApp((state) => state.currentPlate);
  const plater = useApp((state) => state.plater);
  // GLCanvas3D::deselect_all closes the open gizmo (GLCanvas3D.cpp:3063-3071), and so does switching
  // to Preview (gizmos.reset_all_states, Plater.cpp:12789-12793).
  if (gizmo && ((selected === null && gizmo !== "measure") || !shown)) setGizmo(null);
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
      instance.onPick = (objectId) => {
        if (!measureOpen.current) selectObject(objectId);
      };
      // A right click on an object selects it and, while no gizmo is open, shows the object menu at the
      // cursor; elsewhere it deselects (GLCanvas3D::on_mouse RightUp, GLCanvas3D.cpp:5411-5471;
      // Plater::priv::on_right_click, Plater.cpp:14201-14263).
      instance.onContextPick = (hit, at) => {
        if (measureOpen.current) return;
        if (!hit) {
          selectObject(null);
          setMenu(null);
          return;
        }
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
  }, []);

  // set_current_panel binds the shown canvas's events and unbinds the hidden one's
  // (GLCanvas3D::bind_event_handlers / unbind_event_handlers, Plater.cpp:12740-12787).
  useEffect(() => {
    if (!viewport || !shown) return;
    const instance = viewport;
    const onKey = (event: KeyboardEvent) => {
      if (!isShortcut(event) || event.altKey) return;
      const key = event.key.toLowerCase();
      // GLCanvas3D::on_char without Ctrl: I / O zoom in / out; GLGizmosManager::open_gizmo_by_shortcut
      // (GLGizmosManager.cpp:548-568): M, R and S open or close a gizmo of the selection.
      if (!cmdDown(event) && (key === "i" || key === "o")) {
        instance.zoomBy(key === "i" ? 1 : -1);
        return;
      }
      if (!cmdDown(event) && key === "q") {
        event.preventDefault();
        void autoOrient(event.shiftKey);
        return;
      }
      // TogglePrintable (`Shortcuts.cpp:91`): GLCanvas3D posts the object
      // menu's toggle body (`GLCanvas3D.cpp:4231`, `Plater.cpp:8105`).
      if (!cmdDown(event) && key === "v") {
        event.preventDefault();
        void togglePrintableSelection();
        return;
      }
      // CloneSelected (`Shortcuts.cpp:86`, Ctrl+K): the object menu's Clone
      // dialog for the selected object (`Plater::clone_selection`).
      if (cmdDown(event) && key === "k") {
        event.preventDefault();
        const chosen = selectedInstanceKeys();
        if (chosen.length > 0) useApp.setState({ cloneDialog: chosen });
        return;
      }
      const mode = GIZMO_KEYS[key];
      if (!cmdDown(event) && mode) {
        const state = useApp.getState();
        const available =
          mode === "measure"
            ? measureTargets(state.scene, state.filamentSelection).length > 0
            : mode === "assemble"
              ? measureTargets(state.scene, state.filamentSelection).length >= 2
              : state.selectedObject !== null &&
                (mode !== "cut" || cutAvailability(state.scene, state.selectedObject, state.filamentSelection));
        if (available) setGizmo((open) => (open === mode ? null : mode));
        return;
      }
      const preset = VIEW_KEYS[event.key];
      if (!preset || !cmdDown(event)) return;
      event.preventDefault();
      instance.setView(preset);
      if (preset === "plate") instance.zoomTo("bed");
      setActive(preset);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [viewport, shown]);

  // `theme` switches the CSS variables that themeColors() reads.
  // oxlint-disable-next-line react/exhaustive-effect-dependencies
  useEffect(() => viewport?.setColors(themeColors()), [viewport, theme]);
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
  useColorPainting(viewport, scene);

  // The Preview canvas draws the current plate only (GLCanvas3D::_render: `only_current` off the View3D canvas).
  const drawn = useMemo(
    () => (editable || !scene ? scene : currentPlateScene(scene, currentPlate)),
    [editable, scene, currentPlate],
  );
  useEffect(() => {
    const origins = scene?.plates.map(({ origin }): [number, number] => origin ?? [0, 0]);
    const shape = bedFromSettings(scene?.settings ?? null);
    if (!origins?.length) viewport?.setBed(shape);
    else if (editable) viewport?.setBed(shape, origins, currentPlate);
    else viewport?.setBed(shape, [origins[currentPlate]], 0);
  }, [viewport, scene, currentPlate, editable]);
  useEffect(() => {
    viewport?.setScene(drawn, filamentPalette(selection, loaded?.settings ?? null, loaded?.filamentSlots));
  }, [viewport, drawn, loaded, selection]);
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
      viewport?.flatten.set([], [], undefined);
      return;
    }
    let cancelled = false;
    void plater
      .layOnFacePlanes(index, 0)
      .then((planes) => {
        if (cancelled) return;
        viewport.flatten.set(
          planes,
          instance.matrix,
          (plane) => void layOnFaceInstance({ object: index, instance: 0 }, plane.normal),
        );
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      viewport.flatten.set([], [], undefined);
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
  useEffect(() => {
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
      ),
    [viewport, selected, selectedInstance, coordinates, layerHeightOverlay, editable, shown],
  );
  // The Preview canvas (not editable) compiles the toolpath programs on mount, before a result arrives.
  useEffect(() => {
    if (viewport && !editable) viewport.compileToolpathPrograms();
  }, [viewport, editable]);
  // A layout effect: a result is set before its first enabled view below.
  useLayoutEffect(() => viewport?.setToolpaths(toolpaths), [viewport, toolpaths]);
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
    if (sectionRatio === 0) {
      viewport.section.setPlane(null);
      viewport.section.setCaps([]);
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
    const bounds =
      (scene ? sectionSceneBounds(scene, currentPlate) : null) ?? (drawn ? sectionSceneBounds(drawn, 0) : null);
    if (!bounds) {
      viewport.section.setPlane(null);
      return;
    }
    const plane = sectionPlaneFor(normal, sectionRatio, bounds);
    viewport.section.setPlane(plane);
    const token = ++sectionToken.current;
    let cancelled = false;
    void (async () => {
      if (!plater) return;
      const cuts = [];
      for (const object of drawn?.objects ?? []) {
        const objectIndex = scene?.objects.findIndex(({ id }) => id === object.id) ?? -1;
        if (!scene || objectIndex < 0) continue;
        for (const [instanceIndex] of object.instances.entries()) {
          for (const [volumeIndex, volume] of object.volumes.entries()) {
            if (volume.type !== "ModelPart") continue;
            const cut = await plater.sectionCut(objectIndex, instanceIndex, volumeIndex, normal, plane.offset, token);
            if (cancelled || token !== sectionToken.current) return;
            if (!cut) continue;
            for (const island of cut.islands) {
              if (island.triangles.length === 0) continue;
              const positions = new Float32Array(island.triangles.length * 9);
              island.triangles.forEach((tri, i) => {
                positions.set(tri[0], i * 9);
                positions.set(tri[1], i * 9 + 3);
                positions.set(tri[2], i * 9 + 6);
              });
              cuts.push({ positions });
            }
          }
        }
      }
      if (!cancelled) {
        viewport.section.setCaps(cuts);
        viewport.render();
      }
    })().catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [viewport, editable, drawn, scene, currentPlate, sectionRatio, sectionNormal, plater]);

  const instances = useMemo(() => instancesProbe(scene), [scene]);

  return (
    <div className="viewport" data-instances={instances}>
      <div className="viewport-canvas" ref={host} data-testid="viewport" />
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
      {editable && scene && <CanvasToolbar viewport={viewport} />}
      {editable && plater && (
        <PlaterToolbar
          gizmo={gizmo}
          viewport={viewport}
          onGizmo={setGizmo}
          brushWidth={brushWidth}
          layerHeightControls={layerHeightControls}
        />
      )}
      {menu && (
        <ObjectMenu
          objectId={menu.objectId}
          volume={menu.volume}
          position={menu.at}
          onClose={() => setMenu(null)}
          onCopies={() => setCopies(menu.objectId)}
          onClone={(index) => useApp.setState({ cloneDialog: objectInstanceKeys(index) })}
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
