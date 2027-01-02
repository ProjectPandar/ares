import type {
  CoordinateType,
  PlatePictures,
  Scene,
  SelectionGeometry,
  SelectionTransformOperation,
  Toolpaths,
} from "@ares-slicer/wasm";
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import {
  type BedBuildOptions,
  buildPlates,
  PlateTextCache,
  type PlateMaterials,
  recolorPlates,
  setBedView,
} from "./bed";
import { BedScene } from "./bedScene";
import type { BedModelAsset } from "./bedModel";
import type { BedTextureAsset } from "./bedTexture";
import { ViewportSection } from "./viewportSection";
import { LineMaterial } from "three/addons/lines/LineMaterial.js";
import { LineSegments2 } from "three/addons/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/addons/lines/LineSegmentsGeometry.js";
import { BrimEarsTool } from "./brimEars/tool";
import type { BedShape } from "./bedShape";
import * as camera from "./camera";
import { zoomToBox } from "./camera";
import { attachCameraNavigation } from "./cameraNavigation";
import { viewerProbesEnabled } from "./viewerProbe";
import { CutPlaneOverlay } from "./cutPlane";
import { disposeGeometries } from "./dispose";
import { FlattenPlanes } from "./flattenPlanes";
import { type GizmoMode, Gizmos } from "./gizmos";
import { SelectionState } from "./selectionState";
import { SelectionBox, orientedBox, boxPositions } from "./selectionBox";
import { currentSelectionMode } from "../state/selectionMode";
import { selectionTransform, type SelectionKey } from "../state/selectionTransform";
import { attachInstanceDrag, instanceDragHit, type DragPreview, type EditHandlers } from "./instanceDrag";
import type { SelectionDragData } from "./selectionDrag";
import { flatSelectionKeys, type SelectionTransformState } from "../state/selectionTransform";
import { CenterOfMassOverlay, type CenterOfMassView } from "./centerOfMass";
import { selectByRectangle } from "../state/selectionRectangle";
import { SelectionRectangleTool } from "./selectionRectangleTool";
import { LayerHeightMaterial, type LayerHeightOverlay } from "./layerHeightTexture";
import { LayerRangeHints, type LayerRangeHint } from "./layerRangeHints";
import {
  applySelectionMaterials,
  applySmoothNormals,
  buildInstances,
  ModelMaterials,
  type SceneSmoothNormals,
  printVolumeFromScene,
  updateInstances,
} from "./models";
import { OutlinePass } from "./outlinePass";
import { shadowUniforms, type ShadowUniforms } from "./objectShader";
import { ShadowMap } from "./shadows";
import { PostProcess } from "./postProcess";
import { staticLightDirEye, type ShadowMode } from "./shadowLight";
import { ObjectLabels } from "./objectLabels";
import type { FilamentSelection } from "../state/filamentAssignment";
import type { PreferencesConfig } from "../state/preferences";
import { useApp } from "../state/store";
import { useSupportBrush } from "../state/supportPainting";
import { useSeamBrush } from "../state/seamPainting";
import { useFuzzyBrush } from "../state/fuzzyPainting";
import { useColorBrush } from "../state/colorPainting";
import { wheelGapArea } from "../state/gapFill";
import { PaintOverlay } from "./paintOverlay";
import { ViewportMeasure } from "./viewportMeasure";
import { PaintedVolumes } from "./paintedVolumes";
import { attachPicking } from "./picking";
import { type GhostHeadsByPlate, rebuildGhosts, syncGhosts } from "./imexGhosts";
import { PlatePickProbe } from "./platePick";
import { type PlateIconAction, type PlateIconInput, PlateIcons } from "./plateIcons";
import { plateThumbnails } from "./plateThumbnails";
import { capturePlatePictures, type PlatePictureKind } from "./platePictures";
import { type SharedGl, sharedGl } from "./sharedGl";
import type { ToolpathFilter } from "./toolpathMesh";
import type { ViewportColors } from "./viewportColors";
import { ViewportToolpaths } from "./viewportToolpaths";
import { SinkingContours } from "./sinkingContours";
import { CutSectionView } from "./cutSection";
import { type CameraProjection, ViewCamera } from "./viewCamera";
export type { ViewportColors } from "./viewportColors";
export type CenterOfMassDragEvent =
  { kind: "preview"; object: number; instance: number; delta: number[] } | { kind: "end"; committed: boolean };
THREE.Object3D.DEFAULT_UP.set(0, 0, 1);
/** Three.js plater canvas: bed plus object instances, orbit camera, and picking. */
export class Viewport {
  readonly #gl: SharedGl;
  readonly #renderer: THREE.WebGLRenderer;
  readonly #scene = new THREE.Scene();
  readonly #camera = new ViewCamera(35, 1, 0.5, 20000);
  readonly #controls: OrbitControls;
  readonly #resize: ResizeObserver;
  readonly #models = new THREE.Group();
  readonly #wireframe = new THREE.Group();
  readonly section: ViewportSection;
  readonly #wireframeMaterial = new THREE.LineBasicMaterial({
    color: 0xffffff,
  });
  readonly #meshBooleanFrames = new THREE.Group();
  readonly cutSection: CutSectionView;
  #bed = new THREE.Group();
  readonly #bedScene: BedScene;
  readonly #plateTexts = new PlateTextCache();
  readonly #plateIcons = new PlateIcons();
  readonly #ghosts = new THREE.Group();
  readonly #ghostTooltip: HTMLDivElement;
  readonly #ghostSwatch: HTMLSpanElement;
  readonly #ghostLabel: HTMLSpanElement;
  #imexGhostHeads: GhostHeadsByPlate = null;
  #filamentColours: readonly string[] = [];
  readonly #iconTooltip: HTMLDivElement;
  #iconTooltipTimer: number | null = null;
  #iconTooltipKey = "";
  #iconTooltipAt: [number, number] | null = null;
  readonly #sinkingContours = new SinkingContours();
  #bedView?: { lookingDown: boolean; colors: ViewportColors; hasModel: boolean };
  readonly #toolpaths: ViewportToolpaths;
  #bedShape: BedShape = {
    polygon: [
      [0, 0],
      [256, 0],
      [256, 256],
      [0, 256],
    ],
    height: 256,
  };
  #plateOrigins: readonly (readonly [number, number])[] = [[0, 0]];
  #currentPlate = 0;
  readonly #plateMaterials: PlateMaterials;
  readonly #modelMaterials: ModelMaterials;
  #listeners: AbortController | null = null;
  #attached = false;
  /** A zoom requested while hidden, applied with the shown size (`Camera::requires_zoom_to_*`). */
  #pendingZoom: camera.ZoomTarget | null = null;
  /** Delivers the render after the requesting task. */
  readonly #renderTask = new MessageChannel();
  #dirty = false;
  /** The last fitted container size. */
  #size: [number, number] = [0, 0];
  readonly #viewportSize = new THREE.Vector2();
  readonly #shadow: ShadowUniforms = shadowUniforms();
  readonly #outline = new OutlinePass(this.#shadow);
  readonly #shadowMap: ShadowMap;
  readonly #postProcess = new PostProcess();
  readonly #selectionBox: SelectionBox;
  readonly #objectLabels: ObjectLabels;
  #outlineEnabled = false;
  #overhang = false;
  #overhangNormalZ = -Math.cos((31 * Math.PI) / 180);
  #paintSlopeAngle: number | null = null;
  #xrayEnabled = false;
  #labelsEnabled = false;
  readonly #selection = new SelectionState(this.#models);
  #selectionTargets: readonly FilamentSelection[] = [];
  #selectionTransform: SelectionTransformState | null = null;
  #selectionGeometry: SelectionGeometry | null = null;
  #selectionGeometryRequest = 0;
  #selectionDragging = false;
  readonly #layerHeight = new LayerHeightMaterial();
  readonly #layerRangeHints: LayerRangeHints;
  readonly #flatten: FlattenPlanes;
  readonly #paintOverlay: PaintOverlay;
  onPick?: (
    target: { object: number; volume: number; instance: number } | null,
    keys: { toggle: boolean; alt: boolean; shift: boolean },
  ) => void;
  onVolumePick?: (objectId: number, volume: number) => void;
  onPickPlate?: (plate: number) => void;
  onPlateIcon?: (plate: number, action: PlateIconAction) => void;
  onPlateIconMenu?: (plate: number, at: [number, number]) => void;
  onGhostClick?: (ghost: { plate: number; head: number }, at: [number, number]) => void;
  /** A right click without a drag where instances can be edited. */
  onContextPick?: (target: { object: number; volume: number; instance: number } | null, at: [number, number]) => void;
  /** A double click without a drag on an object volume (`GLCanvas3D.cpp:5622-5655`). */
  onDoublePick?: (target: { object: number; volume: number } | null) => void;
  /** Where one instance can be edited. */
  #edit?: EditHandlers;
  readonly #gizmos: Gizmos;
  readonly #measure: ViewportMeasure;
  readonly #centerOfMass: CenterOfMassOverlay;
  readonly #selectionRectangle: SelectionRectangleTool;
  #centerOfMassEnabled = false;
  /** Called with a dragged instance's world delta (column-major 16 numbers), then with the drag's end. */
  onCenterOfMassDrag?: ((event: CenterOfMassDragEvent) => void) | undefined;
  readonly cutPlane: CutPlaneOverlay;
  readonly painted = new PaintedVolumes(() => this.setSelected(this.#selection.object));
  readonly brimEars: BrimEarsTool;
  /** Mesh data of the drawn scene. */
  #positions: Float32Array | null = null;
  #loadedScene: Scene | null = null;
  /** The user started orbiting away from a preset view. */
  onOrbit?: () => void;
  /** An automatic projection switch; the menu and stored config follow through one writer. */
  onProjectionChange?: (projection: CameraProjection) => void;
  /** The camera's world-to-view rotation as last drawn. */
  #turn: readonly number[] | null = null;
  readonly #turnListeners = new Set<() => void>();
  readonly #drawListeners = new Set<() => void>();
  #preferences: PreferencesConfig = useApp.getState().preferences;
  #preview = false;
  #realisticView = false;
  #smoothNormals: SceneSmoothNormals | null = null;
  #smoothNormalsApplied = false;
  readonly #platePicks = new PlatePickProbe();
  #layerEditing = false;
  #showWireframe = false;
  #cutClip: { normal: [number, number, number]; offset: number } | null = null;
  #cutClipSide: boolean | null = null;
  #cutViewNormal: [number, number, number] | null = null;
  #cutFromBelow = false;
  #cutSideListener?: (fromBelow: boolean) => void;
  #overlays = { axes: true, grid: true };
  #bedOptions: BedBuildOptions = {};
  #touchStartDirection: THREE.Vector3 | null = null;
  constructor(
    readonly container: HTMLElement,
    colors: ViewportColors,
  ) {
    this.#gl = sharedGl(colors);
    this.#renderer = this.#gl.renderer;
    this.#plateMaterials = this.#gl.plateMaterials;
    this.#modelMaterials = new ModelMaterials(this.#shadow);
    this.#shadowMap = new ShadowMap(this.#scene, this.#shadow);
    this.#renderTask.port1.onmessage = () => {
      if (this.#dirty) this.#draw();
    };
    this.#controls = new OrbitControls(this.#camera);
    this.#controls.enableDamping = false;
    // Mouse/wheel navigation is GLCanvas3D's in cameraNavigation.ts; OrbitControls stays for touch.
    this.#controls.mouseButtons = { LEFT: undefined, MIDDLE: undefined, RIGHT: undefined };
    this.#controls.addEventListener("change", () => {
      if (
        this.#touchStartDirection &&
        this.#camera.getWorldDirection(new THREE.Vector3()).distanceTo(this.#touchStartDirection) > 1e-6
      )
        this.#autoType("perspective");
      this.#placeGizmo();
    });
    this.#controls.addEventListener("start", () => {
      this.#touchStartDirection = this.#camera.getWorldDirection(new THREE.Vector3());
      this.onOrbit?.();
    });
    this.#controls.addEventListener("end", () => {
      this.#touchStartDirection = null;
    });
    this.#camera.position.set(0, -500, 500);
    this.#bedScene = new BedScene(this.#plateMaterials, this.#bedShape);
    this.#scene.add(
      this.#models,
      this.#bedScene.modelGroup,
      this.#bed,
      this.#bedScene.textureGroup,
      this.#wireframe,
      this.#plateIcons.group,
      this.#ghosts,
      this.#meshBooleanFrames,
      this.#sinkingContours,
    );
    this.#toolpaths = new ViewportToolpaths(this.#gl, this.#scene, container);
    this.section = new ViewportSection(
      this.#renderer,
      this.#camera,
      this.#scene,
      this.#modelMaterials,
      this.#toolpaths,
    );
    this.cutSection = new CutSectionView(this.#scene);
    this.#iconTooltip = document.createElement("div");
    this.#iconTooltip.className = "plate-icon-tooltip";
    this.#iconTooltip.setAttribute("role", "tooltip");
    container.appendChild(this.#iconTooltip);
    this.#ghostTooltip = document.createElement("div");
    this.#ghostTooltip.className = "imex-ghost-tooltip";
    this.#ghostTooltip.setAttribute("role", "tooltip");
    this.#ghostSwatch = document.createElement("span");
    this.#ghostSwatch.className = "imex-ghost-swatch";
    this.#ghostSwatch.setAttribute("aria-hidden", "true");
    this.#ghostLabel = document.createElement("span");
    this.#ghostTooltip.append(this.#ghostSwatch, this.#ghostLabel);
    container.appendChild(this.#ghostTooltip);
    this.#plateIcons.onChanged = () => this.render();
    this.#paintOverlay = new PaintOverlay(this.#scene, this.#camera);
    this.cutPlane = new CutPlaneOverlay(this.#scene, this.#camera, container, () => this.render());
    this.#gizmos = new Gizmos(this.#scene, this.#camera, container, () => this.#placeGizmo());
    this.#flatten = new FlattenPlanes(this.#scene, this.#camera, () => this.render());
    this.brimEars = new BrimEarsTool(this.#camera, this.#scene, this.#models, container, () => this.render());
    this.#layerRangeHints = new LayerRangeHints(this.#scene);
    this.#resize = new ResizeObserver(() => this.#fitCanvas());
    this.#resize.observe(container);
    this.#measure = new ViewportMeasure(this.#renderer, this.#camera, this.#models, this.#scene, container, () =>
      this.render(),
    );
    this.#centerOfMass = new CenterOfMassOverlay(this.#scene, this.#camera, this.#controls.target, container, () =>
      this.render(),
    );
    this.section.setPlaneListener((plane) => this.#centerOfMass.setSectionPlane(plane));
    this.#selectionBox = new SelectionBox(this.#scene);
    // The selection frame and plate capture also draw into a linear target; compile both output spaces once.
    this.#renderer.compile(this.#scene, this.#camera);
    const linearTarget = new THREE.WebGLRenderTarget(1, 1);
    const previousTarget = this.#renderer.getRenderTarget();
    this.#renderer.setRenderTarget(linearTarget);
    this.#renderer.compile(this.#scene, this.#camera);
    this.#renderer.setRenderTarget(previousTarget);
    linearTarget.dispose();
    this.#objectLabels = new ObjectLabels(container);
    this.#selectionRectangle = new SelectionRectangleTool(
      container,
      this.#renderer.domElement,
      this.#camera,
      this.#models,
      this.#renderer,
      () => this.render(),
      {
        enabled: () => this.#attached && !this.#preview,
        canStart: (event) => {
          const mode = this.#gizmos.mode;
          if (mode !== null && mode !== "move" && mode !== "rotate" && mode !== "scale" && mode !== "flatten") {
            return false;
          }
          if (this.#layerHeight.overlay !== undefined) return false;
          if (mode === "flatten") return !this.#flatten.hit(this.#renderer.domElement, event);
          if (mode !== null && this.#gizmos.hit(this.#ray(event.clientX, event.clientY))) return false;
          return true;
        },
        blocked: (event) => this.#centerOfMass.detailsContains(event.clientX, event.clientY),
        finalize: (hits, options) => selectByRectangle(hits, options),
      },
    );
    this.setColors(colors);
  }
  worldToClient(point: readonly [number, number, number]): [number, number] {
    return this.#measure.worldToClient(point);
  }

  /** Toolpath bounds in world space: the G-code-only fallback for `_get_section_view_plane` (`GLCanvas3D.cpp:12257-12261`). */
  toolpathBox(): [number, number, number, number, number, number] | null {
    const box = this.#toolpaths.boundingBox();
    return box ? [box.min.x, box.min.y, box.min.z, box.max.x, box.max.y, box.max.z] : null;
  }
  measureRay(clientX: number, clientY: number) {
    return this.#measure.ray(clientX, clientY);
  }
  measurePixelSize(point: readonly [number, number, number]): number {
    return this.#measure.pixelSize(point);
  }
  /** Its tab is shown: take the shared canvas and its events, fit it, and draw. */
  attach() {
    const canvas = this.#renderer.domElement;
    this.container.appendChild(canvas);
    this.#listeners = new AbortController();
    const { signal } = this.#listeners;
    const painting = () =>
      this.#edit &&
      (this.#gizmos.mode === "mmuSegmentation" ||
        this.#gizmos.mode === "supportPainting" ||
        this.#gizmos.mode === "seamPainting" ||
        this.#gizmos.mode === "fuzzyPainting")
        ? this.#selection.group()
        : undefined;
    this.painted.attach(canvas, this.#camera, painting, signal, (event, start) => {
      if (this.painted.active === "color") {
        const brush = useColorBrush.getState();
        if (brush.tool === "circle" || brush.tool === "sphere" || brush.tool === "triangle") {
          if (brush.verticalOnly) return { x: start.x, y: event.clientY };
          if (brush.horizontalOnly) return { x: event.clientX, y: start.y };
        }
      } else if (this.painted.active === "support") {
        const brush = useSupportBrush.getState();
        if (brush.verticalOnly) return { x: start.x, y: event.clientY };
        if (brush.horizontalOnly) return { x: event.clientX, y: start.y };
      } else if (this.painted.active === "seam" && useSeamBrush.getState().verticalOnly) {
        return { x: start.x, y: event.clientY };
      }
      return { x: event.clientX, y: event.clientY };
    });
    this.brimEars.attach(canvas, signal);
    canvas.addEventListener(
      "wheel",
      (event) => {
        if (!event.ctrlKey || !painting()) return;
        const step = event.deltaY < 0 ? 1 : -1;
        if (this.painted.active === "color") {
          const brush = useColorBrush.getState();
          if (brush.tool === "circle" || brush.tool === "sphere") {
            event.preventDefault();
            const radius = Math.min(8, Math.max(0.1, brush.radius + step * 0.2));
            useColorBrush.setState({ radius: Math.round(radius * 100) / 100 });
          } else if (brush.tool === "fill" && brush.edgeDetection) {
            event.preventDefault();
            useColorBrush.setState({ smartFillAngle: Math.min(90, Math.max(0, brush.smartFillAngle + step)) });
          } else if (brush.tool === "heightRange") {
            event.preventDefault();
            const height = Math.min(8, Math.max(0.1, brush.height + step * 0.2));
            useColorBrush.setState({ height: Math.round(height * 100) / 100 });
          } else if (brush.tool === "gapFill") {
            event.preventDefault();
            wheelGapArea(step);
          }
        } else if (this.painted.active === "support") {
          const brush = useSupportBrush.getState();
          if (brush.tool === "circle" || brush.tool === "sphere") {
            event.preventDefault();
            const radius = Math.min(8, Math.max(0.4, brush.radius + step * 0.2));
            useSupportBrush.setState({ radius: Math.round(radius * 100) / 100 });
          } else if (brush.tool === "fill") {
            event.preventDefault();
            useSupportBrush.setState({ smartFillAngle: Math.min(90, Math.max(0, brush.smartFillAngle + step)) });
          } else if (brush.tool === "gapFill") {
            event.preventDefault();
            wheelGapArea(step);
          }
        } else if (this.painted.active === "seam") {
          event.preventDefault();
          const radius = Math.min(8, Math.max(0.05, useSeamBrush.getState().radius + step * 0.2));
          useSeamBrush.setState({ radius: Math.round(radius * 100) / 100 });
        } else if (this.painted.active === "fuzzy") {
          const brush = useFuzzyBrush.getState();
          if (brush.tool === "circle" || brush.tool === "sphere") {
            event.preventDefault();
            const radius = Math.min(8, Math.max(0.4, brush.radius + step * 0.2));
            useFuzzyBrush.setState({ radius: Math.round(radius * 100) / 100 });
          } else if (brush.tool === "fill") {
            event.preventDefault();
            useFuzzyBrush.setState({ smartFillAngle: Math.min(90, Math.max(0, brush.smartFillAngle + step)) });
          }
        }
      },
      { capture: true, passive: false, signal },
    );
    this.#centerOfMass.attach(canvas, signal);
    this.#selectionRectangle.attach(signal);
    attachCameraNavigation(
      {
        canvas,
        camera: this.#camera,
        target: this.#controls.target,
        preferences: () => this.#preferences,
        enabled: () => this.#controls.enabled,
        onOrbit: () => this.onOrbit?.(),
        render: () => this.#placeGizmo(),
        sceneBox: () => this.#sceneBox(),
        projectionBox: () => this.#projectionBox(),
        orbitTarget: (control) => this.#orbitTarget(control),
        panAnchor: (x, y) => this.#panAnchor(x, y),
        autoType: (preferred) => this.#autoType(preferred),
      },
      signal,
    );
    this.#centerOfMass.attachAfterCamera(canvas, signal);
    this.#controls.connect(canvas);
    attachPicking(
      canvas,
      this.#camera,
      this.#models,
      () => (this.onPickPlate || this.onPlateIcon ? [this.#bed, this.#plateIcons.group] : []),
      {
        onPick: (target, keys) => this.onPick?.(target, keys),
        onVolumePick: (object, volume) => this.onVolumePick?.(object, volume),
        onPickPlate: (plate) => this.onPickPlate?.(plate),
        onPlateIcon: (plate, action) => {
          if (this.#plateIcons.setHover(null)) this.render();
          this.#showIconTooltip(null);
          this.onPlateIcon?.(plate, action);
        },
        onPlateIconMenu: (plate, at) => {
          if (this.#plateIcons.setHover(null)) this.render();
          this.#showIconTooltip(null);
          this.onPlateIconMenu?.(plate, at);
        },
        onPlateIconHover: (hover, at) => {
          if (this.#plateIcons.setHover(hover)) this.render();
          this.#showIconTooltip(hover && at ? { ...hover, at } : null);
        },
        onGhostHover: (ghost, at) => this.#showGhostTooltip(ghost && at ? { ...ghost, at } : null),
        onGhostClick: (ghost, at) => {
          this.#showGhostTooltip(null);
          this.onGhostClick?.(ghost, at);
        },
        ghosts: () => this.#ghosts,
        ghostPickingEnabled: () => this.#ghostPickingEnabled(),
        onContextPick: (target, at) => this.#edit && this.onContextPick?.(target, at),
        visible: (point) => this.section.visible(point),
        onDoublePick: (target) => this.#edit && this.onDoublePick?.(target),
        layerEditing: () => this.#layerEditing,
      },
      signal,
    );
    this.#flatten.attach(canvas, signal);
    attachInstanceDrag(
      canvas,
      this.#controls,
      this.#camera,
      {
        hit: (raycaster) =>
          instanceDragHit(this.#models, !!this.#edit && this.#models.visible, this.#gizmos, this.#selection, raycaster),
        previewed: (preview: DragPreview) => this.#dragPreviewed(preview),
        ended: (committed) => {
          this.#sinkingContours.end(committed);
          this.#selectionDragging = false;
          this.#placeGizmo();
          this.onCenterOfMassDrag?.({ kind: "end", committed });
        },
        blocked: (event) => this.#centerOfMass.detailsContains(event.clientX, event.clientY),
        selection: () => this.#selectionDragData(),
      },
      () => this.#edit,
      signal,
    );
    canvas.addEventListener(
      "pointermove",
      (event) => {
        if (this.#sinkingContours.size === 0 || event.buttons) return;
        const rect = canvas.getBoundingClientRect();
        const pointer = new THREE.Vector2(
          ((event.clientX - rect.left) / rect.width) * 2 - 1,
          -((event.clientY - rect.top) / rect.height) * 2 + 1,
        );
        const raycaster = new THREE.Raycaster();
        raycaster.setFromCamera(pointer, this.#camera);
        const hit = raycaster.intersectObjects(this.#sinkingContours.pickRoots(this.#models), true)[0];
        let target: { object: number; volume: number; instance: number } | null = null;
        if (hit?.object instanceof THREE.Mesh) {
          const ref = hit.object.parent?.userData.ref as { object: number; instance: number } | undefined;
          if (ref)
            target = { object: ref.object, volume: hit.object.userData.volumeIndex as number, instance: ref.instance };
        }
        const keys = target === null ? [] : (selectionTransform(this.#loadedScene, this.#selectionTargets)?.keys ?? []);
        const selected =
          target !== null &&
          keys.some((key) => key[0] === target.object && key[1] === target.volume && key[2] === target.instance);
        if (this.#sinkingContours.hover(target, selected)) this.render();
      },
      { signal },
    );
    this.#attached = true;
    this.#size = [0, 0];
    this.#syncCenterOfMass();
    this.#fitCanvas();
  }
  #dragPreviewed(preview: DragPreview) {
    this.#sinkingContours.preview(preview.target, preview.delta);
    this.#selectionDragging = true;
    this.#placeGizmo();
    this.onCenterOfMassDrag?.({
      kind: "preview",
      object: preview.target.object,
      instance: preview.target.instance,
      delta: preview.delta.toArray(),
    });
  }
  setCenterOfMassDragHandler(handler: ((event: CenterOfMassDragEvent) => void) | undefined) {
    this.onCenterOfMassDrag = handler;
  }
  /** The center-of-mass markers shown by the current tab, or null. */
  setCenterOfMass(view: CenterOfMassView | null) {
    this.#centerOfMass.setView(view);
    this.#syncCenterOfMass();
  }
  setCenterOfMassEnabled(enabled: boolean) {
    this.#centerOfMassEnabled = enabled;
    this.#syncCenterOfMass();
  }
  #syncCenterOfMass() {
    const mode = this.#gizmos.mode;
    const allowed = mode === null || mode === "move" || mode === "rotate" || mode === "scale" || mode === "flatten";
    this.#centerOfMass.setVisible(this.#centerOfMassEnabled && this.#attached && allowed);
  }
  /** Its tab is hidden: the canvas's events leave it and it draws nothing. */
  detach() {
    this.#attached = false;
    this.#selectionRectangle.clear();
    this.#listeners!.abort();
    this.#controls.disconnect();
  }

  setPreferences(preferences: PreferencesConfig) {
    const previous = this.#preferences;
    this.#preferences = preferences;
    if (
      previous.phongShading !== preferences.phongShading ||
      previous.realisticPreview !== preferences.realisticPreview ||
      previous.shadows !== preferences.shadows ||
      previous.fxaaEnabled !== preferences.fxaaEnabled ||
      previous.phongSsao !== preferences.phongSsao ||
      previous.realisticGloss !== preferences.realisticGloss
    )
      this.#syncShading();
  }

  setPreview(preview: boolean) {
    this.#preview = preview;
    this.#syncShading();
  }

  /** View menu Realistic View row (`GLCanvas3D.cpp:8640-8647`, `11372-11378`). */
  setRealisticView(enabled: boolean) {
    this.#realisticView = enabled;
    this.#syncShading();
  }

  #realistic() {
    return this.#realisticView && (!this.#preview || this.#preferences.realisticPreview);
  }

  #shadowMode(): ShadowMode {
    return this.#realistic() ? this.#preferences.shadows : "off";
  }

  #syncShading() {
    const realistic = this.#realistic();
    const phong = realistic && this.#preferences.phongShading;
    const shadows = this.#shadowMode() !== "off";
    const shadingChanged = this.#modelMaterials.setShading(phong, realistic);
    const shadowsChanged = this.#modelMaterials.setShadows(shadows);
    this.#outline.setShadows(shadows);
    if (shadingChanged || shadowsChanged)
      this.setSelected(
        this.#selection.object,
        this.#layerHeight.overlay ?? null,
        this.#selection.instance,
        this.#selection.coordinates,
        this.#selectionTargets,
      );
    this.render();
  }

  /** Core smooth normals for the current mesh arrays; null restores the flat normals. */
  setSmoothNormals(normals: SceneSmoothNormals | null, positions: Float32Array, indices: Uint32Array) {
    if (positions !== this.#positions || indices !== this.#loadedScene?.indices) return;
    if (!normals) {
      if (!this.#smoothNormalsApplied) return;
      this.#smoothNormals = null;
      this.#smoothNormalsApplied = false;
      applySmoothNormals(this.#models, null);
      this.render();
      return;
    }
    if (this.#smoothNormals === normals) return;
    this.#smoothNormals = normals;
    this.#smoothNormalsApplied = true;
    applySmoothNormals(this.#models, normals);
    this.render();
  }

  #plateBox(origin: readonly [number, number]) {
    const box = new THREE.Box3();
    for (const [x, y] of this.#bedShape.polygon) box.expandByPoint(new THREE.Vector3(x + origin[0], y + origin[1], 0));
    return box;
  }

  #plateCenter() {
    const box = this.#plateBox(this.#origin);
    return box.isEmpty() ? null : box.getCenter(new THREE.Vector3());
  }

  #modelsBox(currentPlateOnly: boolean) {
    const box = new THREE.Box3();
    const plate = currentPlateOnly ? this.#plateBox(this.#origin) : null;
    for (const child of this.#models.children) {
      const part = new THREE.Box3().setFromObject(child);
      if (part.isEmpty()) continue;
      if (plate) {
        const center = part.getCenter(new THREE.Vector3());
        if (center.x < plate.min.x || center.x > plate.max.x || center.y < plate.min.y || center.y > plate.max.y)
          continue;
      }
      box.union(part);
    }
    return box;
  }

  /** GLCanvas3D::_max_bounding_box(true, true, true) (GLCanvas3D.cpp:8047-8081). */
  #projectionBox() {
    const box = this.#modelsBox(false);
    const toolpaths = this.#toolpaths.boundingBox();
    if (toolpaths) box.union(toolpaths);
    for (const origin of this.#plateOrigins) box.union(this.#plateBox(origin));
    return box;
  }

  /** GLCanvas3D::scene_bounding_box (GLCanvas3D.cpp:2300-2316) with the printable height. */
  #sceneBox() {
    const box = this.#projectionBox();
    if (!box.isEmpty()) {
      box.min.z = Math.min(box.min.z, -this.#bedShape.height);
      box.max.z = Math.max(box.max.z, this.#bedShape.height);
    }
    return box;
  }

  #ray(clientX: number, clientY: number) {
    const rect = this.#renderer.domElement.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1,
    );
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(pointer, this.#camera);
    return raycaster;
  }

  #planePoint(raycaster: THREE.Raycaster) {
    return raycaster.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 0, 1), 0), new THREE.Vector3());
  }

  /** GLCanvas3D::get_camera_orbit_target (GLCanvas3D.cpp:12286-12342). */
  #orbitTarget(control: boolean) {
    const mode = this.#gizmos.mode;
    const sceneTool =
      mode === "supportPainting" || mode === "seamPainting" || mode === "mmuSegmentation" || mode === "fuzzyPainting";
    if (sceneTool) {
      const selected = this.#selection.group();
      const box = selected ? new THREE.Box3().setFromObject(selected) : this.#modelsBox(false);
      return box.isEmpty() ? null : { pivot: box.getCenter(new THREE.Vector3()), limits: false };
    }
    if (this.#preferences.useFreeCamera) return null;
    if (control) {
      const rect = this.#renderer.domElement.getBoundingClientRect();
      const ray = this.#ray(rect.left + rect.width / 2, rect.top + rect.height / 2);
      const hit = this.#models.visible ? ray.intersectObject(this.#models, true)[0]?.point : undefined;
      const point = hit ?? this.#planePoint(ray);
      if (!point) return null;
      point.z = 0;
      return { pivot: point, limits: true };
    }
    if (this.#preview) {
      const center = this.#plateCenter();
      return center ? { pivot: center, limits: true } : null;
    }
    const selected = this.#selection.group();
    if (selected) {
      const box = new THREE.Box3().setFromObject(selected);
      if (!box.isEmpty()) return { pivot: box.getCenter(new THREE.Vector3()), limits: true };
    }
    const objects = this.#modelsBox(true);
    if (!objects.isEmpty()) return { pivot: objects.getCenter(new THREE.Vector3()), limits: true };
    const center = this.#plateCenter();
    return center ? { pivot: center, limits: true } : null;
  }

  /** GLCanvas3D::get_camera_pan_anchor (GLCanvas3D.cpp:12344-12397). */
  #panAnchor(clientX: number, clientY: number) {
    if (this.#camera.projection === "orthographic") return this.#controls.target.clone();
    const ray = this.#ray(clientX, clientY);
    const hit = this.#models.visible ? ray.intersectObject(this.#models, true)[0] : undefined;
    if (hit) {
      const depth = hit.point
        .clone()
        .sub(this.#camera.position)
        .dot(this.#camera.getWorldDirection(new THREE.Vector3()));
      if (depth > 1e-6) return hit.point.clone();
    }
    const forward = this.#camera.getWorldDirection(new THREE.Vector3());
    if (Math.abs(forward.z) < 0.05) return null;
    const point = this.#planePoint(ray);
    if (!point) return null;
    const depth = point.clone().sub(this.#camera.position).dot(forward);
    return depth > 1e-6 && depth < this.#camera.far ? point : null;
  }

  setColors(colors: ViewportColors) {
    this.#scene.background = new THREE.Color(colors.background);
    recolorPlates(this.#plateMaterials, colors);
    this.render();
  }
  /** The bed shape at every plate origin; toolpaths and plate zoom follow the current plate. */
  setBed(
    shape: BedShape,
    origins: readonly (readonly [number, number])[] = [[0, 0]],
    current = 0,
    options: BedBuildOptions = {},
  ) {
    this.#bedShape = shape;
    this.#plateOrigins = origins;
    this.#currentPlate = current;
    this.#bedOptions = options;
    this.#bedScene.place(shape, origins, current);
    this.#buildBed();
    this.#rebuildGhosts();
    this.#bedView = undefined;
    this.container.dataset.plates = JSON.stringify({ origins, current });
    this.container.dataset.bed = JSON.stringify(shape);
    this.container.dataset.imexTheme = options.imex?.theme ?? "";
    this.#bed.updateMatrixWorld(true);
    const zones: { plate: number; kind: string; min: [number, number]; max: [number, number] }[] = [];
    this.#bed.traverse((object) => {
      const tag = object.userData.imexZone as { plate: number; kind: string } | undefined;
      if (!tag) return;
      const box = new THREE.Box3().setFromObject(object);
      zones.push({ ...tag, min: [box.min.x, box.min.y], max: [box.max.x, box.max.y] });
    });
    this.container.dataset.imexZones = JSON.stringify(zones);
    this.#toolpaths.place(this.#origin);
  }

  /** The bed at every plate; the View menu's switches belong to every build. */
  #buildBed() {
    this.#scene.remove(this.#bed);
    disposeGeometries(this.#bed);
    this.#bed = buildPlates(this.#bedShape, this.#plateOrigins, this.#currentPlate, this.#plateMaterials, {
      ...this.#bedOptions,
      showAxes: this.#overlays.axes,
      showGrid: this.#overlays.grid,
      texts: this.#plateTexts,
    });
    this.#scene.add(this.#bed);
    this.#bedView = undefined;
    this.render();
  }

  /** The plate icon column and plate name edit icon (`PartPlate::render_icons`); null hides them (Preview). */
  setPlateIcons(input: PlateIconInput | null) {
    this.#plateIcons.set(input);
    this.#showIconTooltip(null);
    this.render();
  }

  #showIconTooltip(hover: { plate: number; action: PlateIconAction; at: [number, number] } | null) {
    if (!hover) {
      if (this.#iconTooltipTimer !== null) window.clearTimeout(this.#iconTooltipTimer);
      this.#iconTooltipTimer = null;
      this.#iconTooltipKey = "";
      this.#iconTooltipAt = null;
      this.#iconTooltip.style.display = "none";
      return;
    }
    this.#iconTooltipAt = hover.at;
    const text = this.#plateIcons.tooltip(hover.plate, hover.action);
    const key = `${hover.plate}:${hover.action}:${text}`;
    if (key !== this.#iconTooltipKey) {
      this.#iconTooltipKey = key;
      this.#iconTooltip.textContent = text;
      if (this.#iconTooltip.style.display === "block") {
        this.#placeIconTooltip();
      } else if (this.#iconTooltipTimer === null) {
        // `GLCanvas3D::Tooltip::render` shows the text after 500 ms.
        this.#iconTooltipTimer = window.setTimeout(() => {
          this.#iconTooltipTimer = null;
          this.#placeIconTooltip();
        }, 500);
      }
    } else if (this.#iconTooltip.style.display === "block") {
      this.#placeIconTooltip();
    }
  }

  #ghostPickingEnabled() {
    if (!this.#edit) return false;
    const mode = this.#gizmos.mode;
    return !(
      mode === "mmuSegmentation" ||
      mode === "supportPainting" ||
      mode === "seamPainting" ||
      mode === "fuzzyPainting"
    );
  }

  #showGhostTooltip(hover: { plate: number; head: number; filament: number | null; at: [number, number] } | null) {
    if (!hover) {
      this.#ghostTooltip.style.display = "none";
      return;
    }
    const colour = hover.filament === null ? "#000000" : (this.#filamentColours[hover.filament - 1] ?? "#000000");
    this.#ghostSwatch.style.background = colour;
    this.#ghostLabel.textContent =
      hover.filament === null
        ? `T${hover.head + 1} — no filament routed\nAdd an extruder in the Machine tab so this head has a filament slot.`
        : `T${hover.head + 1} -> filament ${hover.filament}`;
    this.#ghostTooltip.style.display = "flex";
    this.#ghostTooltip.style.visibility = "hidden";
    this.#ghostTooltip.style.whiteSpace = "pre";
    const rect = this.container.getBoundingClientRect();
    let x = Math.max(0, hover.at[0] - rect.left + 16);
    let y = Math.max(0, hover.at[1] - rect.top + 16);
    const width = this.#ghostTooltip.offsetWidth;
    const height = this.#ghostTooltip.offsetHeight;
    x = Math.min(x, Math.max(0, this.container.clientWidth - width));
    y = Math.min(y, Math.max(0, this.container.clientHeight - height));
    this.#ghostTooltip.style.left = `${x}px`;
    this.#ghostTooltip.style.top = `${y}px`;
    this.#ghostTooltip.style.visibility = "visible";
  }

  #syncGhosts() {
    const probes = syncGhosts(this.#ghosts, this.#filamentColours);
    this.container.dataset.imexGhosts = JSON.stringify(
      probes.map((probe) => ({ ...probe, client: this.worldToClient(probe.center) })),
    );
  }

  #rebuildGhosts() {
    this.#showGhostTooltip(null);
    this.#models.updateMatrixWorld(true);
    rebuildGhosts(
      this.#ghosts,
      this.#models,
      this.#loadedScene,
      this.#currentPlate,
      this.#imexGhostHeads,
      this.#filamentColours,
    );
    this.#syncGhosts();
  }

  /** The composed query's ghost heads; null hides ghosts (Preview, non-IMEX, other tools). */
  setImexGhosts(heads: GhostHeadsByPlate) {
    this.#imexGhostHeads = heads;
    this.#rebuildGhosts();
    this.render();
  }

  #placeIconTooltip() {
    const at = this.#iconTooltipAt;
    if (!at) return;
    const rect = this.container.getBoundingClientRect();
    const canvasWidth = this.container.clientWidth;
    const canvasHeight = this.container.clientHeight;
    this.#iconTooltip.style.display = "block";
    this.#iconTooltip.style.visibility = "hidden";
    this.#iconTooltip.style.whiteSpace = "pre";
    this.#iconTooltip.style.maxWidth = "none";
    let width = this.#iconTooltip.offsetWidth;
    if (width > canvasWidth) {
      this.#iconTooltip.style.whiteSpace = "pre-wrap";
      this.#iconTooltip.style.maxWidth = `${canvasWidth}px`;
      width = this.#iconTooltip.offsetWidth;
    }
    const height = this.#iconTooltip.offsetHeight;
    // `GLCanvas3D::Tooltip::render`: x and y clamped into the canvas, y + 16.
    const x = Math.min(Math.max(at[0] - rect.left, 0), Math.max(0, canvasWidth - width));
    const y = Math.min(Math.max(at[1] - rect.top + 16, 0), Math.max(0, canvasHeight - height));
    this.#iconTooltip.style.left = `${x}px`;
    this.#iconTooltip.style.top = `${y}px`;
    this.#iconTooltip.style.visibility = "visible";
  }

  /** The selected printer's bed STL (`Bed3D::render_model`); null keeps the flat default bed. */
  setBedModel(asset: BedModelAsset | null) {
    this.#bedScene.setModel(asset);
    this.#bedView = undefined;
    this.render();
  }

  #syncBedView() {
    const lookingDown = new THREE.Vector3(0, 0, -1).applyQuaternion(this.#camera.quaternion).z < 0;
    const hasModel = this.#bedScene.hasModel;
    if (
      lookingDown === this.#bedView?.lookingDown &&
      this.#plateMaterials.colors === this.#bedView?.colors &&
      hasModel === this.#bedView?.hasModel
    )
      return;
    setBedView(this.#bed, this.#plateMaterials, lookingDown, hasModel);
    this.#bedScene.sync(lookingDown);
    this.#bedView = { lookingDown, colors: this.#plateMaterials.colors, hasModel };
  }

  /** The selected plate logo or BBL bed-type/cali textures (`PartPlate::render_logo`). */
  setBedTexture(asset: BedTextureAsset | null) {
    this.#bedScene.setTexture(asset);
    this.#bedView = undefined;
    this.render();
  }

  /** ViewPlate (PartPlateList::select_plate_view): plate topfront around the current plate centre, same distance. */
  viewPlate() {
    const center = this.#plateCenter();
    if (!center) return;
    const distance = this.#camera.position.distanceTo(this.#controls.target);
    const eye = new THREE.Vector3(0, -Math.SQRT1_2, Math.SQRT1_2);
    this.#camera.position.copy(center).addScaledVector(eye, distance);
    this.#controls.target.copy(center);
    this.#camera.lookAt(center);
    this.#camera.updateMatrixWorld();
    this.#controls.update();
    this.#autoType("perspective");
    this.render();
  }

  /** Camera local axes in world space (view rotation inverse): shortcut camera-space movement. */
  cameraAxes() {
    this.#camera.updateMatrixWorld();
    const right = new THREE.Vector3().setFromMatrixColumn(this.#camera.matrixWorld, 0).toArray() as [
      number,
      number,
      number,
    ];
    const up = new THREE.Vector3().setFromMatrixColumn(this.#camera.matrixWorld, 1).toArray() as [
      number,
      number,
      number,
    ];
    return { right, up };
  }

  get #origin(): readonly [number, number] {
    return this.#plateOrigins[this.#currentPlate] ?? [0, 0];
  }
  setScene(scene: Scene | null, colours: readonly string[]) {
    this.#loadedScene = scene;
    this.#filamentColours = colours;
    this.#modelMaterials.setFilaments(colours);
    this.#modelMaterials.setPrintVolume(printVolumeFromScene(scene?.printVolume));
    if (scene && scene.positions === this.#positions && updateInstances(this.#models, scene)) {
      this.#measure.applyVisibility();
      this.setSelected(this.#selection.object);
      this.#syncGhosts();
      return;
    }
    this.#clearWireframes();
    disposeGeometries(this.#models);
    this.#models.clear();
    if (scene && viewerProbesEnabled()) {
      this.container.dataset.modelBuilds = String(Number(this.container.dataset.modelBuilds ?? "0") + 1);
    }
    this.#positions = scene?.positions ?? null;
    this.#smoothNormals = null;
    this.#smoothNormalsApplied = false;
    if (scene) {
      for (const group of buildInstances(scene, this.#modelMaterials)) this.#models.add(group);
    }
    this.#models.updateMatrixWorld(true);
    this.#measure.applyVisibility();
    this.setSelected(this.#selection.object);
    this.#rebuildGhosts();
  }
  setSinkingContours(
    contours: readonly { object: number; volume: number; instance: number; vertices: Float32Array }[] | null,
  ) {
    const changed = this.#sinkingContours.set(contours);
    this.container.dataset.sinkingContours = String(this.#sinkingContours.size);
    if (changed) this.render();
  }
  setMeasureSelection(selected: number[] | null) {
    this.#measure.setSelection(selected);
  }
  measureHit(clientX: number, clientY: number) {
    return this.#measure.hit(clientX, clientY);
  }
  setMeasureBusy(busy: boolean) {
    this.#measure.busy(busy);
  }
  setMeasureOverlay(root: THREE.Object3D | null) {
    this.#measure.setOverlay(root);
  }
  /** The open gizmo on the selected object's first instance, or on a whole selection. */
  #placeGizmo() {
    const visible = this.#edit && this.#models.visible;
    if (this.#selectionTransform) {
      const base = visible ? this.#selectionGeometry : null;
      let geometry = base;
      if (base && this.#selectionDragging) {
        const preview = orientedBox(this.#models, this.#selectionTransform.keys, this.#selection.coordinates);
        if (preview) {
          const axes = [0, 1, 2].map(
            (column) =>
              new THREE.Vector3().setFromMatrixColumn(preview.matrix, column).toArray() as [number, number, number],
          ) as [[number, number, number], [number, number, number], [number, number, number]];
          const center = new THREE.Vector3().setFromMatrixPosition(preview.matrix);
          geometry = {
            ...base,
            center: [center.x, center.y, center.z],
            size: [
              preview.box.max.x - preview.box.min.x,
              preview.box.max.y - preview.box.min.y,
              preview.box.max.z - preview.box.min.z,
            ],
            axes,
          };
        }
      }
      if (geometry) this.#gizmos.placeSelection(geometry, this.#scaleAxisEnabled());
      else this.#gizmos.place(null);
      this.render();
      return;
    }
    const group = visible ? this.#selection.group() : undefined;
    this.#gizmos.place(group ?? null);
    this.render();
  }
  #scaleAxisEnabled() {
    return this.#selectionTransform?.mode === "volume" && this.#selectionTransform.keys.length === 1;
  }
  #selectionMeshes(selected: readonly SelectionKey[] = this.#selectionTransform?.keys ?? []) {
    const keys = new Set(selected.map((key) => key.join(":")));
    const meshes: THREE.Mesh[] = [];
    for (const group of this.#models.children) {
      const ref = group.userData.ref as { object?: number; instance?: number } | undefined;
      if (ref?.object === undefined || ref.instance === undefined) continue;
      for (const child of group.children) {
        if (!(child instanceof THREE.Mesh)) continue;
        const volume = child.userData.volumeIndex as number | undefined;
        if (volume !== undefined && keys.has(`${ref.object}:${volume}:${ref.instance}`)) meshes.push(child);
      }
    }
    return meshes;
  }
  #refreshSelectionGizmo() {
    const selection = this.#edit?.selection?.state() ?? null;
    const request = ++this.#selectionGeometryRequest;
    if (!selection) {
      this.#selectionTransform = null;
      this.#selectionGeometry = null;
      this.#selection.refresh(this.#gizmos, this.#edit);
      this.#placeGizmo();
      return;
    }
    this.#selectionTransform = selection;
    this.#selectionGeometry = null;
    this.#gizmos.refresh(undefined, undefined, undefined, this.#selection.coordinates);
    this.#placeGizmo();
    void this.#edit!.selection!.geometry(flatSelectionKeys(selection.keys), this.#selection.coordinates)
      .then((geometry) => {
        if (request !== this.#selectionGeometryRequest) return;
        this.#selectionGeometry = geometry;
        this.#placeGizmo();
      })
      .catch((error) => {
        console.error(error);
      });
  }
  #selectionDragData(): SelectionDragData | null {
    const selection = this.#edit?.selection;
    const state = this.#selectionTransform;
    const geometry = this.#selectionGeometry;
    if (!selection || !state || !geometry) return null;
    const { scene } = useApp.getState();
    const keys: readonly SelectionKey[] = state.keys;
    return {
      mode: state.mode,
      keys,
      geometry,
      allGroups: this.#models.children,
      autoDrop: (object, instance) => scene?.objects[object]?.instances[instance]?.auto_drop ?? true,
      transform: (operation: SelectionTransformOperation) =>
        selection.transform(state.mode, flatSelectionKeys(keys), operation),
    };
  }
  setFlattenPlanes(
    planes: readonly import("@ares-slicer/wasm").LayOnFacePlane[],
    instanceMatrix: readonly number[],
    pick?: (plane: import("@ares-slicer/wasm").LayOnFacePlane) => void,
  ) {
    this.#flatten.set(planes, instanceMatrix, pick);
  }

  setLayerRangeHint(hint: LayerRangeHint | null, objectId: number | null, instance: number | null) {
    this.#layerRangeHints.setFromModels(hint, this.#models.children, objectId, instance);
    this.render();
  }

  setEditHandlers(edit: EditHandlers | undefined, mode: GizmoMode | null) {
    this.#edit = edit;
    this.#gizmos.mode = mode;
    if (!this.#ghostPickingEnabled()) this.#showGhostTooltip(null);
    this.painted.setActive(
      mode === "supportPainting"
        ? "support"
        : mode === "seamPainting"
          ? "seam"
          : mode === "fuzzyPainting"
            ? "fuzzy"
            : "color",
    );
    this.#refreshSelectionGizmo();
    this.#syncWireframes();
    this.#syncCenterOfMass();
  }
  setSelected(
    objectId: number | null,
    overlay: LayerHeightOverlay | null = this.#layerHeight.overlay ?? null,
    instance: number | null = this.#selection.instance,
    coordinates: CoordinateType = this.#selection.coordinates,
    targets?: readonly FilamentSelection[],
  ) {
    if (targets !== undefined) this.#selectionTargets = targets;
    this.#selection.select(objectId, instance, coordinates);
    const material = this.#layerHeight.select(objectId, overlay ?? undefined);
    applySelectionMaterials(
      this.#models,
      this.#modelMaterials,
      this.#selectionTargets,
      objectId,
      material,
      this.painted,
    );
    this.#syncWireframes();
    this.#centerOfMass.setLayerHeightEditing(overlay !== null);
    this.#refreshSelectionGizmo();
  }
  /** Rows of the toolpath textures (`AresSlicer.prepareViewerTextures`). */
  get maxTextureSize() {
    return this.#renderer.capabilities.maxTextureSize;
  }
  compileToolpathPrograms() {
    this.#toolpaths.compilePrograms(this.#camera);
  }
  setToolpaths(toolpaths: Toolpaths | null) {
    this.#toolpaths.set(toolpaths, this.#origin);
    this.render();
  }
  /** Recolors the current toolpaths with per-vertex RGBA of the same toolpaths and its optional E2E probe (`ViewColors.colorsProbe`). */
  setToolpathColors(colors: Uint8Array, probe?: string) {
    if (this.#toolpaths.setColors(colors, probe)) this.render();
  }
  /** Shows only the enabled segments and option markers of the current toolpaths. */
  setEnabled(segments: Uint32Array, options: Uint32Array, vertexCount: number) {
    if (this.#toolpaths.setEnabled(segments, options, vertexCount)) this.render();
  }
  /** Shows the tool marker at vertex `vertex` of `toolpaths`, or hides it. */
  setToolMarker(toolpaths: Toolpaths, vertex: number | null) {
    this.#toolpaths.setMarker(toolpaths, vertex, this.#origin);
    this.render();
  }
  setPreviewView(view: ToolpathFilter) {
    this.#toolpaths.setPreviewView(view);
    this.render();
  }
  setModelsVisible(visible: boolean) {
    this.#models.visible = visible;
    this.#placeGizmo();
    this.render();
  }

  #clearMeshBooleanFrames() {
    for (const child of this.#meshBooleanFrames.children) {
      if (child instanceof LineSegments2) {
        child.geometry.dispose();
        (child.material as LineMaterial).dispose();
      }
    }
    this.#meshBooleanFrames.clear();
  }

  /** The Mesh Boolean gizmo's part frames: white source and #009688 tool corner brackets. */
  setMeshBooleanFrames(
    frames: readonly { min: [number, number, number]; max: [number, number, number]; color: number }[] | null,
  ) {
    this.#clearMeshBooleanFrames();
    for (const { min, max, color } of frames ?? []) {
      const positions = boxPositions(
        {
          min: new THREE.Vector3(min[0], min[1], min[2]),
          max: new THREE.Vector3(max[0], max[1], max[2]),
        },
        new THREE.Matrix4(),
        true,
      );
      const material = new LineMaterial({
        color,
        linewidth: 1.5,
        worldUnits: false,
        depthTest: true,
        depthWrite: false,
        depthFunc: THREE.LessEqualDepth,
        polygonOffset: true,
        polygonOffsetFactor: -1,
        polygonOffsetUnits: -1,
        transparent: true,
      });
      const line = new LineSegments2(new LineSegmentsGeometry().setPositions(positions), material);
      line.frustumCulled = false;
      line.renderOrder = 2;
      this.#meshBooleanFrames.add(line);
    }
    this.render();
  }

  #clearWireframes() {
    const overlays: THREE.Mesh[] = [];
    this.#models.traverse((node) => {
      if (node instanceof THREE.Mesh && node.name === "wireframe-overlay") overlays.push(node);
    });
    for (const overlay of overlays) {
      overlay.parent?.remove(overlay);
      const materials = Array.isArray(overlay.material) ? overlay.material : [overlay.material];
      for (const material of materials) material.dispose();
    }
  }

  #volumeWireColor(material: THREE.Material | THREE.Material[], colorPainting: boolean) {
    const first = (Array.isArray(material) ? material[0] : material) as THREE.ShaderMaterial;
    const value = first.uniforms?.uniformColor?.value as THREE.Vector4 | undefined;
    if (value) {
      if (colorPainting) {
        const brightness = 0.2126 * value.x + 0.7152 * value.y + 0.0722 * value.z;
        if (brightness > 0.75) return new THREE.Color().setRGB(0.11, 0.165, 0.208, THREE.SRGBColorSpace);
        return new THREE.Color().setRGB(0.988, 0.988, 0.988, THREE.SRGBColorSpace);
      }
      return new THREE.Color().setRGB(value.x, value.y, value.z, THREE.SRGBColorSpace);
    }
    const basic = first as unknown as THREE.MeshBasicMaterial;
    return basic.color ?? new THREE.Color(1, 1, 1);
  }

  #wireMaterial(color: THREE.Color, _colorPainting: boolean) {
    const material = new THREE.MeshBasicMaterial({ color, wireframe: true, toneMapped: false });
    material.onBeforeCompile = (shader) => {
      shader.vertexShader = shader.vertexShader.replace(
        "#include <project_vertex>",
        "#include <project_vertex>\n\tgl_Position.z -= 0.00001 * abs(gl_Position.w);",
      );
    };
    return material;
  }

  #addWireframe(parent: THREE.Mesh, geometry: THREE.BufferGeometry, materials: THREE.Material | THREE.Material[]) {
    const overlay = new THREE.Mesh(geometry, materials);
    overlay.name = "wireframe-overlay";
    overlay.matrixAutoUpdate = false;
    overlay.raycast = () => {};
    overlay.renderOrder = 2;
    parent.add(overlay);
  }

  #syncWireframes() {
    this.#clearWireframes();
    const colorPainting = this.#gizmos.mode === "mmuSegmentation";
    let meshes = 0;
    if (this.#showWireframe) {
      const bases: THREE.Mesh[] = [];
      this.#models.traverse((node) => {
        if (
          node instanceof THREE.Mesh &&
          node.name !== "paint-overlay" &&
          node.name !== "wireframe-overlay" &&
          node.userData.volumeType === "ModelPart"
        )
          bases.push(node);
      });
      for (const base of bases) {
        this.#addWireframe(
          base,
          base.userData.baseGeometry as THREE.BufferGeometry,
          this.#wireMaterial(this.#volumeWireColor(base.material, colorPainting), colorPainting),
        );
        meshes += 1;
        if (colorPainting) {
          const painted = base.children.find(
            (child): child is THREE.Mesh =>
              child instanceof THREE.Mesh && child.name === "paint-overlay" && child.visible,
          );
          if (painted) {
            const source = Array.isArray(painted.material) ? painted.material : [painted.material];
            const wires = source.map((entry) => this.#wireMaterial(this.#volumeWireColor(entry, true), true));
            this.#addWireframe(painted, painted.geometry, wires.length === 1 ? wires[0] : wires);
            meshes += 1;
          }
        }
      }
    }
    if (viewerProbesEnabled())
      this.container.dataset.wireframe = JSON.stringify({ show: this.#showWireframe, meshes, colorPainting });
    else delete this.container.dataset.wireframe;
  }

  /** `Plater::toggle_show_wireframe` overlay in the Prepare viewport. */
  setShowWireframe(show: boolean) {
    if (this.#showWireframe === show) {
      this.#syncWireframes();
      return;
    }
    this.#showWireframe = show;
    this.#syncWireframes();
    this.render();
  }

  setCutSideListener(listener: ((fromBelow: boolean) => void) | undefined) {
    this.#cutSideListener = listener;
    listener?.(this.#cutFromBelow);
  }

  setCutConnectorClip(plane: { normal: [number, number, number]; offset: number } | null) {
    this.#cutClip = plane;
    this.#cutClipSide = null;
    if (!plane) {
      this.#modelMaterials.setClippingPlane(null);
      this.#renderer.localClippingEnabled = false;
      this.render();
    }
  }

  #updateCutClip() {
    const normal = this.#cutClip?.normal ?? this.#cutViewNormal;
    if (!normal) return;
    const forward = new THREE.Vector3();
    this.#camera.getWorldDirection(forward);
    const dot = forward.x * normal[0] + forward.y * normal[1] + forward.z * normal[2];
    const fromBelow = dot >= 0.05;
    if (fromBelow !== this.#cutFromBelow) {
      this.#cutFromBelow = fromBelow;
      this.#cutSideListener?.(fromBelow);
    }
    const clip = this.#cutClip;
    if (!clip) return;
    const hideUpper = !fromBelow;
    if (this.#cutClipSide === hideUpper) return;
    this.#cutClipSide = hideUpper;
    this.#renderer.localClippingEnabled = true;
    // The section ring is lifted 0.003 along the plane normal (MeshUtils.cpp:322-325); keep it on the shown
    // side by shifting the clip plane 0.01 into the hidden half while connectors are edited (GLGizmoCut.cpp:547-566).
    this.#modelMaterials.setClippingPlane(
      hideUpper
        ? new THREE.Plane(new THREE.Vector3(-clip.normal[0], -clip.normal[1], -clip.normal[2]), clip.offset + 0.01)
        : new THREE.Plane(new THREE.Vector3(clip.normal[0], clip.normal[1], clip.normal[2]), -clip.offset + 0.01),
    );
  }

  setCutColourPlane(plane: { normal: [number, number, number]; offset: number } | null) {
    this.#cutViewNormal = plane?.normal ?? null;
    this.#modelMaterials.setCutPlane(plane);
    this.render();
  }

  /** The Simplify tool's Show wireframe overlay in world coordinates. */
  setWireframe(positions: Float32Array | null) {
    disposeGeometries(this.#wireframe);
    this.#wireframe.clear();
    if (positions?.length) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
      this.#wireframe.add(new THREE.LineSegments(geometry, this.#wireframeMaterial));
    }
    this.render();
  }

  /** View menu Labels row (`GLCanvas3D.cpp:1762,10302`). */
  setObjectLabels(enabled: boolean) {
    this.#labelsEnabled = enabled;
    this.render();
  }

  /** View menu X-Ray row (`GLCanvas3D.cpp:9962-10005`, `xray.fs`): translucent surfaces, no depth writes. */
  setXray(enabled: boolean) {
    if (this.#xrayEnabled === enabled) return;
    this.#xrayEnabled = enabled;
    this.#modelMaterials.setXray(enabled);
    this.setSelected(
      this.#selection.object,
      this.#layerHeight.overlay ?? null,
      this.#selection.instance,
      this.#selection.coordinates,
      this.#selectionTargets,
    );
    this.render();
  }

  /** MainFrame View menu projection switch (`Camera::set_type`, `Camera.cpp:51-60`). */
  setProjection(projection: CameraProjection) {
    this.#camera.setProjection(projection, this.#controls.target);
    this.#placeGizmo();
  }

  setAutoPerspective(enabled: boolean) {
    this.#camera.setAutoPerspective(enabled);
  }

  #autoType(preferred: CameraProjection) {
    if (!this.#camera.autoType(preferred, this.#controls.target)) return;
    this.onProjectionChange?.(this.#camera.projection);
    this.#placeGizmo();
  }

  setView(preset: camera.ViewPreset) {
    this.#camera.up.set(0, 0, 1);
    camera.selectView(this.#camera, this.#controls.target, preset);
    this.#camera.updateMatrixWorld();
    this.#autoType(preset === "iso" || preset === "plate" ? "perspective" : "orthographic");
    this.render();
  }
  /** A view cube drag of `dx`, `dy` pixels orbits like a canvas drag: a turn per canvas height. */
  orbit(dx: number, dy: number) {
    const turn = (2 * Math.PI) / this.container.clientHeight;
    camera.rotateOnSphere(this.#camera, this.#controls.target, -dx * turn, -dy * turn);
    this.#controls.update();
    this.#autoType("perspective");
    this.onOrbit?.();
    this.render();
  }
  /** Calls `listener` after a draw that turned the camera (`useSyncExternalStore`'s subscribe). */
  subscribeTurn = (listener: () => void) => {
    this.#turnListeners.add(listener);
    return () => void this.#turnListeners.delete(listener);
  };
  /** Calls `listener` after every draw (dimension label screen positions). */
  subscribeDraw(listener: () => void) {
    this.#drawListeners.add(listener);
    return () => void this.#drawListeners.delete(listener);
  }
  get turn(): readonly number[] {
    return (this.#turn ??= camera.cameraTurn(this.#camera));
  }
  /** Camera::update_zoom: each step scales the zoom by 1 / (1 - 0.1 * delta), delta clamped to ±4. */
  zoomBy(delta: number) {
    camera.zoomByStep(
      this.#camera,
      this.#controls,
      delta,
      this.#sceneBox(),
      this.container.clientWidth,
      this.container.clientHeight,
    );
    this.render();
  }
  /** GLCanvas3D::zoom_to_volumes / zoom_to_plate / zoom_to_bed. */
  zoomTo(target: camera.ZoomTarget) {
    if (!this.#attached) {
      this.#pendingZoom = target;
      return;
    }
    this.#zoom(target);
    this.render();
  }
  /** GLCanvas3D.cpp:11268-11290: plate view direction, then bed or selected instance. */
  zoomFit() {
    this.setView("plate");
    const group = this.#selection.group();
    if (group) {
      const box = new THREE.Box3().setFromObject(group);
      const center = zoomToBox(this.#camera, box, "objects");
      if (center) {
        this.#controls.target.copy(center);
        this.#controls.update();
      }
      this.render();
      return;
    }
    this.zoomTo("bed");
  }

  /** `GLCanvas3D::zoom_to_selection` (`GLCanvas3D.cpp:2424`): frames the selection; false when nothing is selected. */
  zoomToSelection(): boolean {
    const box = new THREE.Box3();
    this.#models.updateMatrixWorld(true);
    const keys = selectionTransform(this.#loadedScene, useApp.getState().filamentSelection)?.keys ?? [];
    for (const mesh of this.#selectionMeshes(keys)) box.expandByObject(mesh, true);
    if (box.isEmpty() || !this.#attached) return false;
    const center = camera.zoomToBox(this.#camera, box, "objects");
    if (!center) return false;
    this.#controls.target.copy(center);
    this.#controls.update();
    this.render();
    return true;
  }

  #zoom(target: camera.ZoomTarget) {
    camera.zoomToTarget(
      this.#camera,
      this.#controls,
      target,
      this.#models,
      this.#toolpaths,
      this.#bedShape,
      this.#plateOrigins,
      this.#origin,
    );
  }

  /** The raw bottom-up RGBA pictures of every plate for a 3MF export. */
  platePictures(kind: PlatePictureKind): Promise<PlatePictures | undefined> {
    return capturePlatePictures({
      renderer: this.#renderer,
      models: this.#models,
      scene: this.#loadedScene,
      shape: this.#bedShape,
      origins: this.#plateOrigins,
      painted: this.painted,
      palette: this.#modelMaterials.filamentColors(),
      kind,
    });
  }

  /** The plate toolbar thumbnails of every plate (`plateThumbnails`), objects only (no bed). */
  plateThumbnails(size: number): string[] {
    const bed = this.#bed.visible;
    const model = this.#bedScene.modelGroup.visible;
    const texture = this.#bedScene.textureGroup.visible;
    const icons = this.#plateIcons.group.visible;
    this.#bed.visible = false;
    this.#bedScene.modelGroup.visible = false;
    this.#bedScene.textureGroup.visible = false;
    this.#plateIcons.group.visible = false;
    try {
      return plateThumbnails(this.#renderer, this.#scene, this.#bedShape, this.#plateOrigins, size);
    } finally {
      this.#bed.visible = bed;
      this.#bedScene.modelGroup.visible = model;
      this.#bedScene.textureGroup.visible = texture;
      this.#plateIcons.group.visible = icons;
    }
  }
  /**
   * GLCanvas3D renders a changed canvas immediately, not on a display frame
   * (GLCanvas3D.cpp:4810-4811): the requests of one task, e.g. one input
   * event, draw once when it ends.
   */
  render() {
    if (this.#dirty || !this.#attached) return;
    this.#dirty = true;
    this.container.dataset.drawing = "";
    this.#renderTask.port2.postMessage(null);
  }

  /** `is_layers_editing_enabled` (`GLCanvas3D.hpp:1087`): the layer-height tool keeps its clicks. */
  setLayerEditing(enabled: boolean) {
    this.#layerEditing = enabled;
  }

  /** View-menu overlays are given to every bed build, so new plates and printers keep them. */
  setViewEffects(state: { axes: boolean; gridlines: boolean }) {
    if (state.axes === this.#overlays.axes && state.gridlines === this.#overlays.grid) return;
    this.#overlays = { axes: state.axes, grid: state.gridlines };
    this.#buildBed();
  }

  #draw() {
    this.#dirty = false;
    this.#layerRangeHints.updateCamera(this.#camera);
    this.#camera.updateMatrixWorld();
    this.#centerOfMass.update(this.#camera);
    this.#syncBedView();
    this.#syncGhosts();
    this.#updateCutClip();
    this.#renderer.getDrawingBufferSize(this.#viewportSize);
    this.#selectionBox.setResolution(this.#viewportSize.x, this.#viewportSize.y);
    const boxScene = this.#loadedScene;
    const boxKeys =
      this.#gizmos.mode !== null
        ? null
        : (this.#selectionTransform?.keys ??
          (boxScene ? selectionTransform(boxScene, this.#selectionTargets)?.keys : undefined) ??
          null);
    this.#selectionBox.update({
      models: this.#models,
      scene: boxScene,
      keys: boxKeys,
      coordinates: this.#selection.coordinates,
      mode: currentSelectionMode(),
      visible: this.#gizmos.mode === null,
    });
    if (this.#selectionBox.probeCorners.length > 0)
      this.container.dataset.selectionBox = JSON.stringify(this.#selectionBox.probeCorners);
    else delete this.container.dataset.selectionBox;
    this.#objectLabels.update({
      models: this.#models,
      scene: boxScene,
      camera: this.#camera,
      keys: boxKeys,
      currentPlate: this.#currentPlate,
      enabled: this.#labelsEnabled && this.#gizmos.mode === null,
    });
    const shadowMode = this.#shadowMode();
    const casters: THREE.Mesh[] = [];
    let toolpathCaster: { mesh: THREE.Mesh; material: THREE.ShaderMaterial } | null = null;
    let plateBox: THREE.Box3 | null = null;
    if (shadowMode !== "off") {
      if (this.#preview) {
        toolpathCaster = this.#toolpaths.shadowCaster();
        if (toolpathCaster) plateBox = this.#plateBox(this.#origin);
      } else {
        this.#models.updateMatrixWorld(true);
        this.#models.traverseVisible((node) => {
          if (
            node instanceof THREE.Mesh &&
            node.name !== "paint-overlay" &&
            node.userData.volumeType === "ModelPart" &&
            node.parent?.userData.printable === true
          )
            casters.push(node);
        });
        plateBox = this.#plateBox(this.#origin);
      }
    }
    const origin = this.#origin;
    this.#shadowMap.render(
      this.#renderer,
      this.#camera,
      shadowMode,
      casters,
      plateBox,
      this.#bedShape.polygon,
      origin,
      this.#modelMaterials.clippingPlanes,
      toolpathCaster,
    );
    if (viewerProbesEnabled())
      this.container.dataset.shadows = JSON.stringify({
        mode: shadowMode,
        passes: this.#shadowMap.passes,
        valid: this.#shadowMap.valid,
        texture: this.#shadowMap.textureAllocated,
        casters: this.#shadowMap.casterCount,
        light: this.#shadowMap.lightDirection,
      });
    else delete this.container.dataset.shadows;
    const ssao = this.#preferences.phongSsao && this.#realistic();
    const fxaa = this.#preferences.fxaaEnabled;
    const width = this.#viewportSize.x;
    const height = this.#viewportSize.y;
    if (this.#preview) {
      const realistic = this.#realistic();
      const lossy = realistic && (shadowMode !== "off" || ssao);
      const shadowValid = shadowMode !== "off" && this.#shadowMap.valid && this.#shadowMap.depthTexture !== null;
      const lightTopDir =
        shadowMode === "static" ? staticLightDirEye(this.#camera) : new THREE.Vector3(-0.4574957, 0.4574957, 0.7624929);
      this.#toolpaths.setRealistic({
        gloss: realistic && this.#preferences.realisticGloss ? 0.6 : 0,
        shadowMap: shadowValid ? this.#shadowMap.depthTexture : null,
        shadowLightVP: shadowValid ? this.#shadowMap.lightViewProjection : new THREE.Matrix4(),
        shadowIntensity: shadowValid ? 0.35 : 0,
        lightTopDir,
        exposure: lossy ? 1.1 : 1.0,
        saturation: 1.15,
      });
    }
    this.#postProcess.release(ssao, fxaa);
    const target = ssao ? this.#postProcess.begin(this.#renderer, width, height) : null;
    this.#centerOfMass.setSceneHidden(ssao);
    this.#renderer.setRenderTarget(target);
    this.#renderer.autoClear = true;
    this.#renderer.render(this.#scene, this.#camera);
    if (this.#outlineEnabled && !this.#xrayEnabled && this.#models.visible)
      this.#outline.render(
        this.#renderer,
        this.#camera,
        this.#selectionMeshes(boxKeys ?? []),
        this.#modelMaterials,
        width,
        height,
      );
    if (target) this.#postProcess.ssao(this.#renderer, this.#camera, width, height);
    if (this.#preview && this.#toolpaths.hasTranslucentSegments())
      this.#toolpaths.renderTranslucent(this.#renderer, this.#camera);
    if (target) {
      this.#centerOfMass.setSceneHidden(false);
      this.#centerOfMass.renderOverlay(this.#renderer, this.#camera);
    }
    if (fxaa) this.#postProcess.fxaa(this.#renderer, width, height);
    if (viewerProbesEnabled())
      this.container.dataset.post = JSON.stringify({
        fxaa,
        ssao,
        target: this.#postProcess.targetAllocated,
        passes: this.#postProcess.passes,
      });
    else delete this.container.dataset.post;
    this.#camera.updateMatrixWorld();
    this.#platePicks.update(this.container, this.#camera, this.#bedShape, this.#plateOrigins);
    delete this.container.dataset.drawing;
    if (viewerProbesEnabled()) {
      const icons = this.#plateIcons.probe(this.#camera, this.container.clientWidth, this.container.clientHeight);
      if (icons.length > 0) this.container.dataset.plateIcons = JSON.stringify(icons);
      else delete this.container.dataset.plateIcons;
      this.container.dataset.textures = String(this.#renderer.info.memory.textures);
      this.container.dataset.camera = JSON.stringify({
        position: this.#camera.position.toArray(),
        target: this.#controls.target.toArray(),
        up: this.#camera.up.toArray(),
        viewUp: new THREE.Vector3().setFromMatrixColumn(this.#camera.matrixWorld, 1).normalize().toArray(),
        zoom: this.#camera.zoom,
        projection: this.#camera.projection,
        orthoHalfHeight: this.#camera.orthoHalfHeight,
        distance: this.#camera.position.distanceTo(this.#controls.target) / this.#camera.zoom,
      });
    } else delete this.container.dataset.camera;
    const turn = camera.cameraTurn(this.#camera);
    if (turn.some((value, index) => value !== this.#turn?.[index])) {
      this.#turn = turn;
      for (const listener of this.#turnListeners) listener();
    }
    for (const listener of this.#drawListeners) listener();
  }

  /** The painting gizmo's brush cursor at a world point. */
  setPaintCursor(
    shape: "circle" | "sphere" | null,
    point: [number, number, number] | null,
    radius: number,
    color?: string,
  ) {
    this.#paintOverlay.setCursor(shape, point, radius, color);
    this.render();
  }

  /** The View menu "Outline" row (`3DScene.cpp:1362`, default off). */
  setOutline(enabled: boolean) {
    this.#outlineEnabled = enabled;
    this.render();
  }

  #syncSlope() {
    const normalZ =
      this.#paintSlopeAngle !== null
        ? -Math.cos((this.#paintSlopeAngle * Math.PI) / 180)
        : this.#overhang
          ? this.#overhangNormalZ
          : null;
    this.#modelMaterials.setSlopeNormalZ(normalZ);
  }

  /** Support Painting's overhang highlight angle (`use_slope`); null leaves the View menu Overhangs state. */
  setPaintSlope(angleDeg: number | null) {
    this.#paintSlopeAngle = angleDeg === null ? null : Math.min(Math.max(angleDeg, 0), 90);
    this.#syncSlope();
    this.render();
  }

  /** View menu Overhangs row (`GLCanvas3D.cpp:1764`, `3DScene.cpp:1331`). */
  setOverhang(enabled: boolean, normalZ: number) {
    this.#overhang = enabled;
    this.#overhangNormalZ = normalZ;
    this.#syncSlope();
    this.render();
  }

  /** Frees this viewport's geometry; the context and its materials stay. */
  dispose() {
    this.#renderTask.port1.close();
    this.#resize.disconnect();
    this.#controls.dispose();
    this.#clearWireframes();
    disposeGeometries(this.#models);
    disposeGeometries(this.#bed);
    this.#bedScene.dispose();
    this.#plateTexts.dispose();
    this.#plateIcons.dispose();
    this.#clearMeshBooleanFrames();
    if (this.#iconTooltipTimer !== null) window.clearTimeout(this.#iconTooltipTimer);
    this.#iconTooltip.remove();
    this.#flatten.dispose();
    this.brimEars.dispose();
    this.#layerRangeHints.dispose();
    this.#gizmos.dispose();
    this.#paintOverlay.dispose();
    this.cutPlane.dispose();
    this.#layerHeight.dispose();
    this.#toolpaths.dispose();
    this.#centerOfMass.dispose();
    this.#selectionRectangle.dispose();
    this.#outline.dispose();
    this.#shadowMap.dispose();
    this.#postProcess.dispose();
    this.#selectionBox.dispose();
    this.#objectLabels.dispose();
  }
  #fitCanvas() {
    const { clientWidth: width, clientHeight: height } = this.container;
    // GLCanvas3D::_resize returns on an unchanged size (GLCanvas3D.cpp:7895-7902).
    if (!this.#attached || width === 0 || height === 0 || (width === this.#size[0] && height === this.#size[1])) return;
    this.#size = [width, height];
    this.#renderer.setSize(width, height);
    this.#camera.aspect = width / height;
    this.#camera.updateProjectionMatrix();
    // The next render applies a requested zoom with the canvas size (GLCanvas3D.cpp:2574-2597).
    if (this.#pendingZoom) this.#zoom(this.#pendingZoom);
    this.#pendingZoom = null;
    // setSize clears the drawing buffer and resize observers run right before the frame is
    // painted: a render posted to the next task would leave that frame blank.
    this.#draw();
  }
}
