import type { CoordinateType, Scene, Toolpaths } from "@ares-slicer/wasm";
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { buildPlates, type PlateMaterials, recolorPlates } from "./bed";
import type { BedShape } from "./bedShape";
import { rotateOnSphere, selectView, type ViewPreset, zoomToBox, type ZoomTarget } from "./camera";
import { disposeGeometries, disposeTree } from "./dispose";
import { FlattenPlanes } from "./flattenPlanes";
import { type GizmoMode, Gizmos } from "./gizmos";
import { SelectionState } from "./selectionState";
import { attachInstanceDrag, type DragHit, type EditHandlers, type InstanceRef } from "./instanceDrag";
import { LayerHeightMaterial, type LayerHeightOverlay } from "./layerHeightTexture";
import { applySelectionMaterials, buildInstances, type ModelMaterials, updateInstances } from "./models";
import { PaintedVolumes } from "./paintedVolumes";
import { attachPicking } from "./picking";
import { plateThumbnails } from "./plateThumbnails";
import { type SharedGl, sharedGl } from "./sharedGl";
import type { ToolpathFilter } from "./toolpathMesh";
import type { ViewportColors } from "./viewportColors";
import { ViewportToolpaths } from "./viewportToolpaths";

export type { ViewportColors } from "./viewportColors";

THREE.Object3D.DEFAULT_UP.set(0, 0, 1);

/** Three.js plater canvas: bed plus object instances, orbit camera, and picking. */
export class Viewport {
  readonly #gl: SharedGl;
  readonly #renderer: THREE.WebGLRenderer;
  readonly #scene = new THREE.Scene();
  readonly #camera = new THREE.PerspectiveCamera(35, 1, 0.5, 20000);
  readonly #controls: OrbitControls;
  readonly #resize: ResizeObserver;
  readonly #models = new THREE.Group();
  #bed = new THREE.Group();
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
  #pendingZoom: ZoomTarget | null = null;
  /** Delivers the render after the requesting task. */
  readonly #renderTask = new MessageChannel();
  #dirty = false;
  /** The last fitted container size. */
  #size: [number, number] = [0, 0];
  readonly #selection = new SelectionState(this.#models);
  readonly #layerHeight = new LayerHeightMaterial();
  readonly #flatten: FlattenPlanes;
  onPick?: (objectId: number | null) => void;
  /** A right click without a drag where instances can be edited. */
  onContextPick?: (target: { object: number; volume: number } | null, at: [number, number]) => void;
  /** Where one instance can be edited. */
  #edit?: EditHandlers;
  readonly #gizmos: Gizmos;
  #measureOverlay: THREE.Object3D | null = null;
  #measureAllowed: Set<string> | null = null;
  readonly painted = new PaintedVolumes(() => this.setSelected(this.#selection.object));
  /** Mesh data of the drawn scene. */
  #positions: Float32Array | null = null;
  /** The user started orbiting away from a preset view. */
  onOrbit?: () => void;
  /** The camera's world-to-view rotation as last drawn. */
  #turn: readonly number[] | null = null;
  readonly #turnListeners = new Set<() => void>();
  readonly #drawListeners = new Set<() => void>();

  constructor(
    readonly container: HTMLElement,
    colors: ViewportColors,
  ) {
    this.#gl = sharedGl(colors);
    ({
      renderer: this.#renderer,
      plateMaterials: this.#plateMaterials,
      modelMaterials: this.#modelMaterials,
    } = this.#gl);
    this.#renderTask.port1.onmessage = () => {
      if (this.#dirty) this.#draw();
    };
    this.#controls = new OrbitControls(this.#camera);
    this.#controls.enableDamping = false;
    this.#controls.addEventListener("change", () => this.#placeGizmo());
    this.#controls.addEventListener("start", () => this.onOrbit?.());
    this.#camera.position.set(0, -500, 500);

    const hemisphere = new THREE.HemisphereLight(0xffffff, 0x404048, 1.6);
    const key = new THREE.DirectionalLight(0xffffff, 1.6);
    key.position.set(-0.6, -1, 1.4);
    const fill = new THREE.DirectionalLight(0xffffff, 0.5);
    fill.position.set(1, 0.8, 0.6);
    this.#scene.add(hemisphere, key, fill, this.#models, this.#bed);
    this.#toolpaths = new ViewportToolpaths(this.#gl, this.#scene, container);
    this.#gizmos = new Gizmos(this.#scene, this.#camera, container, () => this.#placeGizmo());
    this.#flatten = new FlattenPlanes(this.#scene, this.#camera, () => this.render());
    this.#resize = new ResizeObserver(() => this.#fitCanvas());
    this.#resize.observe(container);
    this.setColors(colors);
  }

  /** Client-space position of a world point under the current camera (dimension labels). */
  worldToClient(point: readonly [number, number, number]): [number, number] {
    const projected = new THREE.Vector3(point[0], point[1], point[2]).project(this.#camera);
    const rect = this.#renderer.domElement.getBoundingClientRect();
    return [rect.left + ((projected.x + 1) / 2) * rect.width, rect.top + ((1 - projected.y) / 2) * rect.height];
  }

  /** The cursor ray for Measure grippers and points (`GLGizmoMeasure.cpp:806-850`). */
  measureRay(
    clientX: number,
    clientY: number,
  ): { origin: [number, number, number]; direction: [number, number, number] } {
    const rect = this.#renderer.domElement.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1,
    );
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(pointer, this.#camera);
    return {
      origin: raycaster.ray.origin.toArray(),
      direction: raycaster.ray.direction.toArray(),
    };
  }

  /** World units of one CSS pixel at `point` (`Camera::get_inv_zoom`). */
  measurePixelSize(point: readonly [number, number, number]): number {
    const target = new THREE.Vector3(point[0], point[1], point[2]);
    const forward = new THREE.Vector3();
    this.#camera.getWorldDirection(forward);
    const depth = target.clone().sub(this.#camera.position).dot(forward);
    return (2 * Math.max(depth, 0.001) * Math.tan((this.#camera.fov * Math.PI) / 360)) / this.container.clientHeight;
  }

  /** Its tab is shown: take the shared canvas and its events, fit it, and draw. */
  attach() {
    const canvas = this.#renderer.domElement;
    this.container.appendChild(canvas);
    this.#listeners = new AbortController();
    const { signal } = this.#listeners;
    const painting = () =>
      this.#edit && this.#gizmos.mode === "mmuSegmentation" ? this.#selection.group() : undefined;
    this.painted.attach(canvas, this.#camera, painting, signal);
    this.#controls.connect(canvas);
    attachPicking(
      canvas,
      this.#camera,
      this.#models,
      {
        onPick: (objectId) => this.onPick?.(objectId),
        onContextPick: (target, at) => this.#edit && this.onContextPick?.(target, at),
      },
      signal,
    );
    this.#flatten.attach(canvas, signal);
    attachInstanceDrag(
      canvas,
      this.#controls,
      this.#camera,
      { hit: (raycaster) => this.#dragHit(raycaster), previewed: () => this.#placeGizmo() },
      () => this.#edit,
      signal,
    );
    this.#attached = true;
    this.#size = [0, 0];
    this.#fitCanvas();
  }

  /** Its tab is hidden: the canvas's events leave it and it draws nothing. */
  detach() {
    this.#attached = false;
    this.#listeners!.abort();
    this.#controls.disconnect();
  }

  setColors(colors: ViewportColors) {
    this.#scene.background = new THREE.Color(colors.background);
    recolorPlates(this.#bed, this.#currentPlate, this.#plateMaterials, colors);
    this.render();
  }

  /** The bed shape at every plate origin; toolpaths and plate zoom follow the current plate. */
  setBed(shape: BedShape, origins: readonly (readonly [number, number])[] = [[0, 0]], current = 0) {
    this.#bedShape = shape;
    this.#plateOrigins = origins;
    this.#currentPlate = current;
    this.#scene.remove(this.#bed);
    disposeGeometries(this.#bed);
    this.#bed = buildPlates(shape, origins, current, this.#plateMaterials);
    this.#scene.add(this.#bed);
    this.container.dataset.plates = JSON.stringify({ origins, current });
    this.#toolpaths.place(this.#origin);
    this.render();
  }

  get #origin(): readonly [number, number] {
    return this.#plateOrigins[this.#currentPlate] ?? [0, 0];
  }

  setScene(scene: Scene | null, colours: readonly string[]) {
    this.#modelMaterials.setFilaments(colours);
    if (scene && scene.positions === this.#positions && updateInstances(this.#models, scene)) {
      this.#applyMeasureVisibility();
      this.setSelected(this.#selection.object);
      return;
    }
    disposeGeometries(this.#models);
    this.#models.clear();
    this.#positions = scene?.positions ?? null;
    if (scene) {
      for (const group of buildInstances(scene, this.#modelMaterials)) this.#models.add(group);
    }
    this.#models.updateMatrixWorld(true);
    this.#applyMeasureVisibility();
    this.setSelected(this.#selection.object);
  }

  /** `toggle_selected_volume_visibility` (GLCanvas3D.cpp:2093): only measured volumes draw while open. */
  setMeasureSelection(selected: number[] | null) {
    this.#measureAllowed =
      selected === null
        ? null
        : new Set(
            Array.from({ length: Math.floor(selected.length / 3) }, (_, index) =>
              selected.slice(index * 3, index * 3 + 3).join("/"),
            ),
          );
    this.#applyMeasureVisibility();
    this.render();
  }

  #applyMeasureVisibility() {
    const allowed = this.#measureAllowed;
    for (const group of this.#models.children) {
      const ref = group.userData.ref as InstanceRef | undefined;
      for (const mesh of group.children) {
        if (!(mesh instanceof THREE.Mesh) || !ref) continue;
        const volume = mesh.userData.volumeIndex as number | undefined;
        mesh.visible = !allowed || (volume !== undefined && allowed.has(`${ref.object}/${ref.instance}/${volume}`));
      }
    }
  }

  /** A Measure-tool hit: object/instance/volume indices, face index and world point. */
  measureHit(
    clientX: number,
    clientY: number,
  ): { target: [number, number, number]; face: number; point: [number, number, number] } | null {
    const rect = this.#renderer.domElement.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1,
    );
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(pointer, this.#camera);
    const hit = raycaster.intersectObject(this.#models, true).find((item) => item.object.visible);
    const ref = hit?.object.parent?.userData.ref as InstanceRef | undefined;
    const volume = hit?.object.userData.volumeIndex as number | undefined;
    if (!hit || hit.faceIndex == null || !ref || volume === undefined) return null;
    return {
      target: [ref.object, ref.instance, volume],
      face: hit.faceIndex,
      point: [hit.point.x, hit.point.y, hit.point.z],
    };
  }

  setMeasureBusy(busy: boolean) {
    this.container.style.cursor = busy ? "progress" : "";
  }

  setMeasureOverlay(root: THREE.Object3D | null) {
    if (this.#measureOverlay) {
      this.#scene.remove(this.#measureOverlay);
      disposeTree(this.#measureOverlay);
    }
    this.#measureOverlay = root;
    if (root) this.#scene.add(root);
    this.render();
  }

  /** The open gizmo on the selected object's first instance, while instances can be edited. */
  #placeGizmo() {
    const group = this.#edit && this.#models.visible ? this.#selection.group() : undefined;
    this.#gizmos.place(group ?? null);
    this.render();
  }
  #dragHit(raycaster: THREE.Raycaster): DragHit | null {
    if (!this.#edit || !this.#models.visible) return null;
    const gizmo = this.#gizmos.hit(raycaster);
    const hit = gizmo ? null : raycaster.intersectObject(this.#models, true)[0];
    const group = gizmo ? this.#selection.group()! : hit?.object.parent;
    return group
      ? { target: group.userData.ref as InstanceRef, group, point: gizmo?.point ?? hit!.point, gizmo }
      : null;
  }

  setFlattenPlanes(
    planes: readonly import("@ares-slicer/wasm").LayOnFacePlane[],
    instanceMatrix: readonly number[],
    pick?: (plane: import("@ares-slicer/wasm").LayOnFacePlane) => void,
  ) {
    this.#flatten.set(planes, instanceMatrix, pick);
  }

  setEditHandlers(edit: EditHandlers | undefined, mode: GizmoMode | null) {
    this.#edit = edit;
    this.#gizmos.mode = mode;
    this.#selection.refresh(this.#gizmos, this.#edit);
    this.#placeGizmo();
  }

  setSelected(
    objectId: number | null,
    overlay: LayerHeightOverlay | null = this.#layerHeight.overlay ?? null,
    instance: number | null = this.#selection.instance,
    coordinates: CoordinateType = this.#selection.coordinates,
  ) {
    this.#selection.select(objectId, instance, coordinates);
    const material = this.#layerHeight.select(objectId, overlay ?? undefined);
    applySelectionMaterials(this.#models, this.#modelMaterials, objectId, material, this.painted);
    this.#selection.refresh(this.#gizmos, this.#edit);
    this.#placeGizmo();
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

  /** Recolors the current toolpaths with per-vertex RGB of the same toolpaths and its optional E2E probe (`ViewColors.colorsProbe`). */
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

  setView(preset: ViewPreset) {
    selectView(this.#camera, this.#controls.target, preset);
    this.#controls.update();
    this.render();
  }

  /** A view cube drag of `dx`, `dy` pixels orbits like a canvas drag: a turn per canvas height. */
  orbit(dx: number, dy: number) {
    const turn = (2 * Math.PI) / this.container.clientHeight;
    rotateOnSphere(this.#camera, this.#controls.target, -dx * turn, -dy * turn);
    this.#controls.update();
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
    return (this.#turn ??= this.#cameraTurn());
  }

  #cameraTurn() {
    this.#camera.updateMatrixWorld();
    const e = this.#camera.matrixWorldInverse.elements;
    return [e[0], e[1], e[2], e[4], e[5], e[6], e[8], e[9], e[10]];
  }

  /** Camera::update_zoom: each step scales the zoom by 1 / (1 - 0.1 * delta), delta clamped to ±4. */
  zoomBy(delta: number) {
    const target = this.#controls.target;
    const scale = 1 - Math.max(-4, Math.min(4, delta)) * 0.1;
    this.#camera.position.sub(target).multiplyScalar(scale).add(target);
    this.#controls.update();
    this.render();
  }

  /** GLCanvas3D::zoom_to_volumes / zoom_to_plate / zoom_to_bed. */
  zoomTo(target: ZoomTarget) {
    if (!this.#attached) {
      this.#pendingZoom = target;
      return;
    }
    this.#zoom(target);
    this.render();
  }

  #zoom(target: ZoomTarget) {
    const box = new THREE.Box3();
    if (target === "objects") {
      box.setFromObject(this.#models);
      const toolpathBox = this.#toolpaths.boundingBox();
      if (toolpathBox) box.union(toolpathBox);
    } else {
      const origins = target === "plates" ? this.#plateOrigins : [this.#origin];
      for (const [ox, oy] of origins) {
        for (const [x, y] of this.#bedShape.polygon) box.expandByPoint(new THREE.Vector3(x + ox, y + oy, 0));
      }
    }
    const center = zoomToBox(this.#camera, box, target);
    if (!center) return;
    this.#controls.target.copy(center);
    this.#controls.update();
  }

  /** The plate toolbar thumbnails of every plate (`plateThumbnails`). */
  plateThumbnails(size: number): string[] {
    return plateThumbnails(this.#renderer, this.#scene, this.#bedShape, this.#plateOrigins, size);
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

  #draw() {
    this.#dirty = false;
    this.#renderer.render(this.#scene, this.#camera);
    delete this.container.dataset.drawing;
    const turn = this.#cameraTurn();
    if (turn.some((value, index) => value !== this.#turn?.[index])) {
      this.#turn = turn;
      for (const listener of this.#turnListeners) listener();
    }
    for (const listener of this.#drawListeners) listener();
  }

  /** Frees this viewport's geometry; the context and its materials stay. */
  dispose() {
    this.#renderTask.port1.close();
    this.#resize.disconnect();
    this.#controls.dispose();
    disposeGeometries(this.#models);
    disposeGeometries(this.#bed);
    this.#flatten.dispose();
    this.#gizmos.dispose();
    this.#layerHeight.dispose();
    this.#toolpaths.dispose();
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
