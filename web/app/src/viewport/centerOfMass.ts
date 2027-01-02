import * as THREE from "three";
import { markerCenter, detailsPayload, fillDetails } from "./centerOfMassDetails";
import { markerRadius, projectPoint, projectedRadius } from "./centerOfMassGeometry";
import { worldUnitsPerPixel } from "./viewCamera";
import { buildOctantSpheres, MARKER_COLORS, markerMaterial, type OctantSpheres } from "./centerOfMassShaders";
import { type SectionPlaneData, sectionPointVisible } from "./sectionViewState";

export type CenterOfMassSum = {
  mass: number;
  volume: number;
  moment: [number, number, number];
  second: [number, number, number];
  cross: [number, number, number];
};

export type CenterOfMassBox = { min: [number, number, number]; max: [number, number, number]; defined: boolean };

export type CenterOfMassMarker = {
  set: number;
  kind: number;
  assembly: boolean;
  name: string;
  object: number | null;
  instance: number | null;
  plate: number | null;
  sum: CenterOfMassSum;
  box: CenterOfMassBox;
};

export type CenterOfMassView = {
  preview: boolean;
  printing: boolean;
  topLayer: number;
  markers: CenterOfMassMarker[];
};

type Picked = { set: number; kind: number; index: number; count: number };
type MarkerMesh = { marker: CenterOfMassMarker; node: THREE.Object3D };

/** Center-of-mass marker overlay for one canvas (`GLCanvas3D.cpp:1162-1440`). */
export class CenterOfMassOverlay {
  readonly #camera: THREE.PerspectiveCamera;
  readonly #target: THREE.Vector3;
  readonly #container: HTMLElement;
  readonly #redraw: () => void;
  readonly #group = new THREE.Group();
  readonly #overlayScene = new THREE.Scene();
  readonly #spheres: OctantSpheres;
  readonly #details: HTMLDivElement;
  readonly #materials = new Map<string, THREE.ShaderMaterial>();
  readonly #meshes: MarkerMesh[] = [];
  #lists: CenterOfMassMarker[][][] = [
    [[], [], [], []],
    [[], [], [], []],
  ];
  #view: CenterOfMassView | null = null;
  #sourceView: CenterOfMassView | null = null;
  #sectionPlane: SectionPlaneData | null = null;
  #visible = false;
  #sceneHidden = false;
  #layerHeightEditing = false;
  #picked: Picked | null = null;
  #detailsMarker: CenterOfMassMarker | null = null;
  #detailsPress: { x: number; y: number } | null = null;

  constructor(
    scene: THREE.Scene,
    camera: THREE.PerspectiveCamera,
    target: THREE.Vector3,
    container: HTMLElement,
    redraw: () => void,
  ) {
    this.#camera = camera;
    this.#target = target;
    this.#container = container;
    this.#redraw = redraw;
    this.#spheres = buildOctantSpheres();
    this.#group.visible = false;
    this.#group.renderOrder = 100_000;
    scene.add(this.#group);
    this.#details = document.createElement("div");
    this.#details.className = "center-of-mass-details";
    this.#details.setAttribute("role", "dialog");
    this.#details.hidden = true;
    this.#details.addEventListener("click", (event) => {
      if ((event.target as HTMLElement).closest("button")) this.hideDetails();
    });
    container.appendChild(this.#details);
  }

  /** The early pointer rules: marker press before selection/tools, presses outside hide details. */
  attach(canvas: HTMLCanvasElement, signal: AbortSignal) {
    canvas.addEventListener(
      "pointerdown",
      (event) => {
        if (!this.#visible) return;
        const inside = this.detailsContains(event.clientX, event.clientY);
        if (event.button === 2) {
          if (inside) {
            event.stopImmediatePropagation();
            event.preventDefault();
          } else {
            this.hideDetails();
          }
          return;
        }
        if (event.button !== 0 || inside) return;
        if (this.#layerHeightEditing) {
          this.hideDetails();
          return;
        }
        const hit = this.#pick(event.clientX, event.clientY);
        if (hit) {
          this.#picked = hit;
          this.#showDetails();
          event.stopImmediatePropagation();
          event.preventDefault();
          return;
        }
        this.hideDetails();
      },
      { capture: true, signal },
    );
    window.addEventListener(
      "keydown",
      (event) => {
        if (event.key !== "Escape" || !this.#picked) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        this.hideDetails();
      },
      { capture: true, signal },
    );
  }

  /** A press on the details still lets camera navigation see it; selection and dragging do not. */
  attachAfterCamera(canvas: HTMLCanvasElement, signal: AbortSignal) {
    canvas.addEventListener(
      "pointerdown",
      (event) => {
        if (!this.#visible || !this.detailsContains(event.clientX, event.clientY)) return;
        if (event.button !== 0 && event.button !== 2) return;
        this.#detailsPress = { x: event.clientX, y: event.clientY };
        event.stopImmediatePropagation();
      },
      { signal },
    );
    canvas.addEventListener(
      "pointerup",
      (event) => {
        const press = this.#detailsPress;
        this.#detailsPress = null;
        if (press && Math.hypot(event.clientX - press.x, event.clientY - press.y) <= 4) {
          event.stopImmediatePropagation();
          event.preventDefault();
        }
      },
      { signal },
    );
    canvas.addEventListener(
      "contextmenu",
      (event) => {
        if (this.detailsContains(event.clientX, event.clientY)) event.stopImmediatePropagation();
      },
      { capture: true, signal },
    );
  }

  setVisible(visible: boolean) {
    if (this.#visible === visible) return;
    this.#visible = visible;
    if (visible) this.#details.dataset.testid = "center-of-mass-details";
    else delete this.#details.dataset.testid;
    this.#syncGroup();
    if (!visible) {
      this.hideDetails();
      delete this.#container.dataset.centerOfMass;
    } else this.#redraw();
  }

  setLayerHeightEditing(editing: boolean) {
    this.#layerHeightEditing = editing;
  }

  setView(view: CenterOfMassView | null) {
    this.#sourceView = view;
    this.#applyView();
  }
  /** `GLCanvas3D.cpp:1196-1200`: the section view cuts markers away by their centres. */
  setSectionPlane(plane: SectionPlaneData | null) {
    if (this.#sectionPlane === plane) return;
    this.#sectionPlane = plane;
    this.#applyView();
  }
  #applyView() {
    const source = this.#sourceView;
    const markers = (source?.markers ?? []).filter((marker) =>
      sectionPointVisible(this.#sectionPlane, markerCenter(marker)),
    );
    this.#view = source ? { ...source, markers } : null;
    this.#lists = [
      [[], [], [], []],
      [[], [], [], []],
    ];
    for (const marker of markers) {
      this.#lists[marker.set][marker.kind].push(marker);
    }
    if (this.#picked && this.#lists[this.#picked.set][this.#picked.kind].length !== this.#picked.count) {
      this.#picked = null;
    }
    this.#rebuildMeshes();
    this.#syncGroup();
    if (this.#picked) this.#showDetails();
    else {
      this.#details.hidden = true;
      this.#detailsMarker = null;
    }
    this.#redraw();
  }

  #syncGroup() {
    this.#group.visible = !this.#sceneHidden && this.#visible && (this.#view?.markers.length ?? 0) > 0;
  }

  /** Hide the markers while the scene is rendered into the post-process target; draw them after SSAO. */
  setSceneHidden(hidden: boolean) {
    if (this.#sceneHidden === hidden) return;
    this.#sceneHidden = hidden;
    this.#syncGroup();
  }

  /** Draw only the markers after the SSAO pass, as `GLCanvas3D.cpp:2986-2987` does. */
  renderOverlay(renderer: THREE.WebGLRenderer, camera: THREE.PerspectiveCamera) {
    if (!this.#group.visible) return;
    const parent = this.#group.parent;
    this.#overlayScene.add(this.#group);
    const previousAutoClear = renderer.autoClear;
    renderer.autoClear = false;
    renderer.render(this.#overlayScene, camera);
    renderer.autoClear = previousAutoClear;
    if (parent) parent.add(this.#group);
  }

  #material(kind: number, octant: number, alpha: number) {
    const key = `${kind}:${octant}:${alpha}`;
    let material = this.#materials.get(key);
    if (!material) {
      const colors = MARKER_COLORS[kind];
      material = markerMaterial(colors[octant], alpha);
      this.#materials.set(key, material);
    }
    return material;
  }

  #rebuildMeshes() {
    for (const mesh of this.#meshes) this.#group.remove(mesh.node);
    this.#meshes.length = 0;
    const view = this.#view;
    if (!view) return;
    const ordered = [...view.markers].sort((left, right) => left.set - right.set || left.kind - right.kind);
    ordered.forEach((marker, index) => {
      const alpha = marker.set === 0 && view.printing ? 0.4 : 1;
      const node = new THREE.Object3D();
      for (let octant = 0; octant < 2; octant++) {
        const mesh = new THREE.Mesh(this.#spheres[octant], this.#material(marker.kind, octant, alpha));
        mesh.renderOrder = index;
        mesh.frustumCulled = false;
        mesh.matrixAutoUpdate = false;
        node.add(mesh);
      }
      this.#group.add(node);
      this.#meshes.push({ marker, node });
    });
  }

  /** Per-draw: fixed pixel radii, details placement and the E2E probe. */
  update(camera: THREE.PerspectiveCamera) {
    camera.updateMatrixWorld();
    const width = this.#container.clientWidth;
    const height = this.#container.clientHeight;
    const target = worldUnitsPerPixel(camera, this.#target, height);
    for (const { marker, node } of this.#meshes) {
      const center = markerCenter(marker);
      const world = target * markerRadius(marker.kind);
      node.position.set(center[0], center[1], center[2]);
      node.scale.setScalar(world);
      node.updateMatrixWorld(true);
    }
    this.#updateDetailsPosition(camera, width, height);
    this.#publish(camera, width, height);
  }

  #publish(camera: THREE.PerspectiveCamera, width: number, height: number) {
    if (!this.#visible || !this.#view) {
      delete this.#container.dataset.centerOfMass;
      return;
    }
    const markers = this.#view.markers.map((marker) => {
      const center = markerCenter(marker);
      const index = this.#lists[marker.set][marker.kind].indexOf(marker);
      const color = MARKER_COLORS[marker.kind][0];
      const alpha = marker.set === 0 && this.#view!.printing ? 0.4 : 1;
      return {
        set: marker.set,
        kind: marker.kind,
        index,
        screen: projectPoint(camera, center, width, height),
        radius: markerRadius(marker.kind),
        color: [color[0], color[1], color[2], alpha],
        center,
        mass: marker.sum.mass,
        box: marker.box,
        assembly: marker.assembly,
        name: marker.name,
      };
    });
    const details =
      this.#picked && this.#detailsMarker ? detailsPayload(this.#view, this.#detailsMarker, this.#picked.set) : null;
    this.#container.dataset.centerOfMass = JSON.stringify({
      markers,
      printing: this.#view.printing,
      topLayer: this.#view.topLayer,
      preview: this.#view.preview,
      picked: this.#picked,
      details,
    });
  }

  #pick(clientX: number, clientY: number): Picked | null {
    if (!this.#view) return null;
    const rect = this.#container.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    const width = this.#container.clientWidth;
    const height = this.#container.clientHeight;
    this.#camera.updateMatrixWorld();
    for (let set = 1; set >= 0; set--) {
      for (let kind = 3; kind >= 0; kind--) {
        const list = this.#lists[set][kind];
        for (let index = 0; index < list.length; index++) {
          const center = markerCenter(list[index]);
          const screen = projectPoint(this.#camera, center, width, height);
          const radius = projectedRadius(this.#camera, center, kind, width, height, this.#target);
          if (Math.hypot(screen[0] - x, screen[1] - y) <= radius) {
            return { set, kind, index, count: list.length };
          }
        }
      }
    }
    return null;
  }

  /** Whether a pointer point is over the open details window. */
  detailsContains(clientX: number, clientY: number): boolean {
    if (!this.#picked || this.#details.hidden) return false;
    const rect = this.#details.getBoundingClientRect();
    return clientX >= rect.left && clientX <= rect.right && clientY >= rect.top && clientY <= rect.bottom;
  }

  #showDetails() {
    if (!this.#picked || !this.#view) return;
    const marker = this.#lists[this.#picked.set][this.#picked.kind][this.#picked.index];
    if (!marker) {
      this.#picked = null;
      this.#details.hidden = true;
      this.#detailsMarker = null;
      return;
    }
    this.#detailsMarker = marker;
    fillDetails(this.#details, this.#view, marker, this.#picked.set);
    this.#details.hidden = false;
    this.update(this.#camera);
    this.#redraw();
  }

  #updateDetailsPosition(camera: THREE.PerspectiveCamera, width: number, height: number) {
    if (!this.#picked || this.#details.hidden) return;
    const marker = this.#detailsMarker;
    if (!marker) return;
    const screen = projectPoint(camera, markerCenter(marker), width, height);
    this.#details.style.left = `${screen[0] + 2 * markerRadius(marker.kind)}px`;
    this.#details.style.top = `${screen[1]}px`;
  }

  hideDetails() {
    if (!this.#picked) return;
    this.#picked = null;
    this.#detailsMarker = null;
    this.#details.hidden = true;
    this.#publish(this.#camera, this.#container.clientWidth, this.#container.clientHeight);
    this.#redraw();
  }

  dispose() {
    this.#group.removeFromParent();
    this.#details.remove();
    for (const material of this.#materials.values()) material.dispose();
    for (const geometry of this.#spheres) geometry.dispose();
  }
}
