import type { CutConnector, CutConnectorValidation, CutPlaneState } from "@ares-slicer/wasm";
import * as THREE from "three";

const PLUG_COLOR = 0xffff00;
const DOWEL_COLOR = 0x808000;
const HOVERED_PLUG_COLOR = 0x00ffff;
const HOVERED_DOWEL_COLOR = 0x008080;
const SELECTED_PLUG_COLOR = 0x808080;
const SELECTED_DOWEL_COLOR = 0x404040;
const INVALID_COLOR = 0xff4d4d;

function sectors(connector: CutConnector) {
  if (connector.attributes.type === "snap") return 32;
  switch (connector.attributes.shape) {
    case "triangle":
      return 3;
    case "square":
      return 4;
    case "hexagon":
      return 6;
    case "circle":
      return 32;
  }
}

function radialGeometry(count: number, topRadius: number) {
  const vertices: number[] = [];
  const indices: number[] = [];
  const push = (x: number, y: number, z: number) => {
    vertices.push(x, y, z);
    return vertices.length / 3 - 1;
  };
  const bottom = push(0, 0, 0);
  const top = push(0, 0, 1);
  const ring: [number, number][] = [];
  for (let index = 0; index < count; index++) {
    const angle = (index / count) * Math.PI * 2;
    ring.push([Math.sin(angle), Math.cos(angle)]);
  }
  for (let index = 0; index < count; index++) {
    const [sx, sy] = ring[index];
    const [nx, ny] = ring[(index + 1) % count];
    const a = push(sx, sy, 0);
    const b = push(nx, ny, 0);
    const c = push(sx * topRadius, sy * topRadius, 1);
    const d = push(nx * topRadius, ny * topRadius, 1);
    indices.push(bottom, a, b, top, d, c, a, c, d, a, d, b);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(vertices, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

function connectorMatrix(state: CutPlaneState, connector: CutConnector, editing: boolean) {
  const matrix = new THREE.Matrix4();
  const r = state.rotation;
  matrix.set(
    r[0],
    r[3],
    r[6],
    state.instanceOffset[0] + connector.position[0],
    r[1],
    r[4],
    r[7],
    state.instanceOffset[1] + connector.position[1],
    r[2],
    r[5],
    r[8],
    state.instanceOffset[2] + connector.position[2],
    0,
    0,
    0,
    1,
  );
  const rotation = new THREE.Matrix4().makeRotationZ(-connector.zAngle);
  const height =
    editing && connector.attributes.type === "dowel" && connector.attributes.style === "prism"
      ? 0.05
      : connector.height;
  const scale = new THREE.Matrix4().makeScale(connector.radius, connector.radius, height);
  return matrix.multiply(rotation).multiply(scale);
}

/** Rendered connector tools and their picking/probe data (`GLGizmoCut3D::render_connectors`). */
export class ConnectorLayer {
  #group = new THREE.Group();
  #meshes: THREE.Mesh[] = [];
  #materials: THREE.MeshBasicMaterial[] = [];
  #dowel: boolean[] = [];
  #selected: boolean[] = [];
  #invalid: boolean[] = [];
  #hovered: number | null = null;
  #screens: [number, number][] = [];
  #worlds: THREE.Vector3[] = [];

  constructor(
    private readonly scene: THREE.Scene,
    private readonly camera: THREE.PerspectiveCamera,
    private readonly container: HTMLElement,
  ) {
    this.scene.add(this.#group);
  }

  set(
    state: CutPlaneState | null,
    connectors: readonly CutConnector[],
    selected: readonly boolean[],
    editing: boolean,
    validation: CutConnectorValidation | null,
  ) {
    this.clear();
    this.#screens = [];
    this.#worlds = [];
    if (!state) {
      delete this.container.dataset.cutConnectors;
      return;
    }
    const rect = this.container.getBoundingClientRect();
    const invalid = new Set(validation?.invalid ?? []);
    const probe = connectors.map((connector, index) => {
      const geometry = radialGeometry(sectors(connector), connector.attributes.style === "frustum" ? 0.5 : 1);
      this.#dowel.push(connector.attributes.type === "dowel");
      this.#selected.push(Boolean(selected[index]));
      this.#invalid.push(invalid.has(index));
      const material = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });
      this.#materials.push(material);
      this.#paint(index, material);
      const mesh = new THREE.Mesh(geometry, material);
      mesh.matrixAutoUpdate = false;
      mesh.matrix.copy(connectorMatrix(state, connector, editing));
      mesh.matrixWorld.copy(mesh.matrix);
      mesh.renderOrder = 5;
      mesh.userData.connectorIndex = index;
      this.#group.add(mesh);
      this.#meshes.push(mesh);
      const world = new THREE.Vector3(
        state.instanceOffset[0] + connector.position[0],
        state.instanceOffset[1] + connector.position[1],
        state.instanceOffset[2] + connector.position[2],
      );
      this.#worlds.push(world.clone());
      const point = world.clone().project(this.camera);
      const screen: [number, number] = [(point.x * 0.5 + 0.5) * rect.width, (-point.y * 0.5 + 0.5) * rect.height];
      this.#screens.push(screen);
      return {
        index,
        position: world.toArray(),
        screen,
        selected: Boolean(selected[index]),
        invalid: invalid.has(index),
        type: connector.attributes.type,
        style: connector.attributes.style,
        shape: connector.attributes.shape,
        radius: connector.radius,
        height: connector.height,
        zAngle: connector.zAngle,
      };
    });
    this.container.dataset.cutConnectors = JSON.stringify({ connectors: probe });
  }

  #paint(index: number, material: THREE.MeshBasicMaterial) {
    const dowel = this.#dowel[index];
    const invalid = this.#invalid[index];
    const hovered = this.#hovered === index;
    const color = invalid
      ? INVALID_COLOR
      : hovered
        ? dowel
          ? HOVERED_DOWEL_COLOR
          : HOVERED_PLUG_COLOR
        : this.#selected[index]
          ? dowel
            ? SELECTED_DOWEL_COLOR
            : SELECTED_PLUG_COLOR
          : dowel
            ? DOWEL_COLOR
            : PLUG_COLOR;
    material.color.setHex(color);
    material.opacity = invalid && !hovered ? 0.5 : 1;
    material.transparent = invalid && !hovered;
  }

  setHovered(index: number | null) {
    const next = index !== null && index >= 0 && index < this.#meshes.length ? index : null;
    if (next === this.#hovered) return;
    this.#hovered = next;
    this.#materials.forEach((material, at) => this.#paint(at, material));
  }

  screen(index: number): [number, number] | null {
    const world = this.#worlds[index];
    if (!world) return null;
    const rect = this.container.getBoundingClientRect();
    const point = world.clone().project(this.camera);
    return [(point.x * 0.5 + 0.5) * rect.width, (-point.y * 0.5 + 0.5) * rect.height];
  }

  hit(raycaster: THREE.Raycaster): number | null {
    if (this.#meshes.length === 0) return null;
    for (const mesh of this.#meshes) mesh.updateMatrixWorld(true);
    for (const hit of raycaster.intersectObjects(this.#meshes, false)) {
      const index = hit.object.userData.connectorIndex as number | undefined;
      if (index !== undefined) return index;
    }
    return null;
  }

  clear() {
    for (const mesh of this.#meshes) {
      mesh.geometry.dispose();
      this.#group.remove(mesh);
    }
    for (const material of this.#materials) material.dispose();
    this.#meshes = [];
    this.#materials = [];
    this.#dowel = [];
    this.#selected = [];
    this.#invalid = [];
    this.#worlds = [];
  }

  dispose() {
    this.clear();
    this.scene.remove(this.#group);
  }
}
