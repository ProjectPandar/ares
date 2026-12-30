import type { Scene, VolumeType } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { FilamentSelection } from "../state/filamentAssignment";
import type { InstanceRef } from "./instanceDrag";
import type { PaintedVolumes } from "./paintedVolumes";
import type { BedShape } from "./bedShape";
import {
  gouraudMaterial,
  hexToRgba,
  NO_PRINT_VOLUME,
  outlineMaterial,
  parseHex,
  renderColor,
  type PrintVolume,
  type Rgba,
} from "./gouraud";

// GLVolume::MODEL_* colours and alphas for non-part volumes (`3DScene.cpp:195-203`).
const VOLUME_STYLE: Record<Exclude<VolumeType, "ModelPart">, Rgba> = {
  NegativeVolume: [0.3, 0.3, 0.3, 0.4],
  ParameterModifier: [1, 1, 0, 0.6],
  SupportEnforcer: [0.3, 0.3, 1, 0.4],
  SupportBlocker: [1, 0.3, 0.3, 0.4],
};

const FALLBACK = "#29b2a3";

/**
 * The instance materials, one per volume type and selection state, built on first use and kept for the
 * context's life (`sharedGl`): the objects draw with the shader GLCanvas3D::_render_objects looks up by name
 * (GLCanvas3D.cpp:9677-9679), which GLShadersManager::init compiles once (GLShadersManager.cpp:22).
 */
export class ModelMaterials {
  readonly #materials = new Map<string, THREE.ShaderMaterial>();
  readonly #outlines = new Map<number, THREE.ShaderMaterial>();
  #filaments: number[] = [];
  #slopeAngle: number | null = null;
  #printVolume: PrintVolume = NO_PRINT_VOLUME;

  get(type: VolumeType, selected: boolean, slot: number) {
    const hex = this.#filaments[slot - 1] ?? this.#filaments[0] ?? parseHex(FALLBACK, FALLBACK);
    const base = type === "ModelPart" ? hexToRgba(hex) : VOLUME_STYLE[type];
    const color = renderColor(base, selected);
    const key = `${type}:${selected}:${type === "ModelPart" ? slot : 0}`;
    const kept = this.#materials.get(key);
    if (kept) {
      kept.uniforms.uniformColor.value.set(...color);
      return kept;
    }
    const material = gouraudMaterial(color, color[3] < 1);
    this.#applyPrintVolume(material);
    this.#materials.set(key, material);
    return material;
  }

  outline(slot: number) {
    const hex = this.#filaments[slot - 1] ?? this.#filaments[0] ?? parseHex(FALLBACK, FALLBACK);
    const color = renderColor(hexToRgba(hex), true);
    const kept = this.#outlines.get(slot);
    if (kept) {
      kept.uniforms.uniformColor.value.set(...color);
      return kept;
    }
    const material = outlineMaterial(color);
    this.#outlines.set(slot, material);
    return material;
  }

  setFilaments(colours: readonly string[]) {
    this.#filaments = colours.map((colour) => parseHex(colour, FALLBACK));
  }

  /** Support Painting's overhang highlight: `normal_z = -cos(angle)` (`GLGizmoFdmSupports.cpp:99, 229, 445`). */
  setSlope(angleDeg: number | null) {
    this.#slopeAngle = angleDeg === null ? null : Math.min(Math.max(angleDeg, 0), 90);
  }

  setPrintVolume(volume: PrintVolume) {
    this.#printVolume = volume;
    for (const material of this.#materials.values()) this.#applyPrintVolume(material);
  }

  #applyPrintVolume(material: THREE.ShaderMaterial) {
    material.uniforms.printVolumeType.value = this.#printVolume.type;
    material.uniforms.printVolumeXY.value.set(...this.#printVolume.xy);
    material.uniforms.printVolumeZ.value.set(...this.#printVolume.z);
  }

  setScreenSize(width: number, height: number) {
    for (const material of this.#outlines.values()) material.uniforms.screenSize.value.set(width, height);
  }

  /** Per-mesh `gouraud` uniforms that depend on the volume transform and state. */
  bind(mesh: THREE.Mesh, owner: THREE.Mesh = mesh) {
    const normal = new THREE.Matrix3();
    mesh.onBeforeRender = (_renderer, _scene, _camera, _geometry, material) => {
      normal.getNormalMatrix(owner.matrixWorld);
      const volumeType = owner.userData.volumeType as VolumeType | undefined;
      const isModelPart = volumeType === "ModelPart";
      const list = Array.isArray(material) ? material : [material];
      for (const item of list) {
        const uniforms = (item as THREE.ShaderMaterial).uniforms;
        if (!uniforms) continue;
        if (uniforms.worldNormalMatrix) uniforms.worldNormalMatrix.value.copy(normal);
        if (uniforms.slopeActive) uniforms.slopeActive.value = this.#slopeAngle !== null && isModelPart;
        if (uniforms.slopeNormalZ)
          uniforms.slopeNormalZ.value = this.#slopeAngle === null ? -1 : -Math.cos((this.#slopeAngle * Math.PI) / 180);
        if (uniforms.printVolumeEnabled)
          uniforms.printVolumeEnabled.value = Boolean(owner.userData.partlyInside) && isModelPart;
      }
    };
  }

  /** The display colour hex values in filament slot order. */
  filamentColors(): readonly number[] {
    return this.#filaments;
  }
}

/** Averaged vertex normals for `is_outline` expansion; the face normals stay for the lighting. */
function addOutlineNormals(geometry: THREE.BufferGeometry) {
  const position = geometry.getAttribute("position");
  const sums = new Map<string, [number, number, number]>();
  const vertex = (index: number) => [position.getX(index), position.getY(index), position.getZ(index)] as const;
  const key = (point: readonly number[]) =>
    `${Math.round(point[0] * 10000)},${Math.round(point[1] * 10000)},${Math.round(point[2] * 10000)}`;
  for (let index = 0; index < position.count; index += 3) {
    const [a, b, c] = [vertex(index), vertex(index + 1), vertex(index + 2)];
    const ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    const normal: [number, number, number] = [
      ab[1] * ac[2] - ab[2] * ac[1],
      ab[2] * ac[0] - ab[0] * ac[2],
      ab[0] * ac[1] - ab[1] * ac[0],
    ];
    for (const point of [a, b, c]) {
      const id = key(point);
      const sum = sums.get(id) ?? [0, 0, 0];
      sum[0] += normal[0];
      sum[1] += normal[1];
      sum[2] += normal[2];
      sums.set(id, sum);
    }
  }
  const outline = new Float32Array(position.count * 3);
  for (let index = 0; index < position.count; index++) {
    const sum = sums.get(key(vertex(index)))!;
    const length = Math.hypot(sum[0], sum[1], sum[2]) || 1;
    outline.set([sum[0] / length, sum[1] / length, sum[2] / length], index * 3);
  }
  geometry.setAttribute("outlineNormal", new THREE.BufferAttribute(outline, 3));
  geometry.computeBoundingBox();
}

/** One group per object instance, holding a mesh per volume. */
export function buildInstances(scene: Scene, materials: ModelMaterials): THREE.Group[] {
  const groups: THREE.Group[] = [];
  for (const [objectIndex, object] of scene.objects.entries()) {
    const geometries = object.volumes.map((volume, volumeIndex) => {
      const indexed = new THREE.BufferGeometry();
      const start = volume.vertexOffset * 3;
      indexed.setAttribute(
        "position",
        new THREE.BufferAttribute(scene.positions.subarray(start, start + volume.vertexCount * 3), 3),
      );
      indexed.setIndex(
        new THREE.BufferAttribute(
          scene.indices.subarray(volume.indexOffset, volume.indexOffset + volume.indexCount),
          1,
        ),
      );
      const geometry = indexed.toNonIndexed();
      geometry.computeVertexNormals();
      addOutlineNormals(geometry);
      return { volume, volumeIndex, geometry };
    });
    for (const [instanceIndex, instance] of object.instances.entries()) {
      const group = new THREE.Group();
      group.matrixAutoUpdate = false;
      group.matrix.fromArray(instance.matrix);
      group.userData.objectId = object.id;
      group.userData.ref = { object: objectIndex, instance: instanceIndex } satisfies InstanceRef;
      for (const { volume, volumeIndex, geometry } of geometries) {
        const mesh = new THREE.Mesh(geometry, materials.get(volume.type, false, volume.effectiveFilament));
        mesh.matrixAutoUpdate = false;
        mesh.matrix.fromArray(volume.matrix);
        mesh.userData.objectId = object.id;
        mesh.userData.volumeType = volume.type;
        mesh.userData.volumeId = volume.id;
        mesh.userData.volumeIndex = volumeIndex;
        mesh.userData.filament = volume.effectiveFilament;
        mesh.userData.baseGeometry = geometry;
        mesh.renderOrder = 1;
        materials.bind(mesh);
        group.add(mesh);
      }
      groups.push(group);
    }
  }
  return groups;
}

/** Plater edits: updates instance matrices and effective filaments when mesh buffers are unchanged. */
export function updateInstances(models: THREE.Group, scene: Scene): boolean {
  const groups = models.children;
  const matrices = scene.objects.flatMap((object) => object.instances.map((instance) => instance.matrix));
  if (groups.length !== matrices.length) return false;
  groups.forEach((group, index) => group.matrix.fromArray(matrices[index]));
  models.updateMatrixWorld(true);
  const objects = new Map(scene.objects.map((object) => [object.id, object]));
  models.traverse((node) => {
    if (!(node instanceof THREE.Mesh) || node.name === "paint-overlay" || node.name === "silhouette") return;
    const object = objects.get(node.userData.objectId as number);
    const volume = object?.volumes.find(({ id }) => id === node.userData.volumeId);
    if (volume) {
      node.userData.filament = volume.effectiveFilament;
      node.matrix.fromArray(volume.matrix);
      node.updateMatrixWorld(true);
    }
  });
  return true;
}

/** Bed outline → `print_volume` (`GLCanvas3D.cpp:9719-9745`): rectangle 0, circle 1, custom 2 (off). */
export function printVolumeFromBed(shape: BedShape, origin: readonly [number, number] = [0, 0]): PrintVolume {
  const points = shape.polygon;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const [x, y] of points) {
    minX = Math.min(minX, x);
    minY = Math.min(minY, y);
    maxX = Math.max(maxX, x);
    maxY = Math.max(maxY, y);
  }
  const epsilon = 1e-4;
  const atCorner = points.every(
    ([x, y]) =>
      (Math.abs(x - minX) < 1e-4 || Math.abs(x - maxX) < 1e-4) &&
      (Math.abs(y - minY) < 1e-4 || Math.abs(y - maxY) < 1e-4),
  );
  if (points.length === 4 && atCorner)
    return {
      type: 0,
      xy: [
        minX + origin[0] - epsilon,
        minY + origin[1] - epsilon,
        maxX + origin[0] + epsilon,
        maxY + origin[1] + epsilon,
      ],
      z: [0, shape.height],
    };
  const centerX = points.reduce((sum, [x]) => sum + x, 0) / points.length + origin[0];
  const centerY = points.reduce((sum, [, y]) => sum + y, 0) / points.length + origin[1];
  const radii = points.map(([x, y]) => Math.hypot(x + origin[0] - centerX, y + origin[1] - centerY));
  const radius = radii[0] ?? 0;
  if (points.length >= 8 && radii.every((value) => Math.abs(value - radius) < 1e-3))
    return { type: 1, xy: [centerX, centerY, radius + epsilon, 0], z: [0, shape.height + epsilon] };
  return NO_PRINT_VOLUME;
}

const EPSILON = 1e-4;

type PrintState = "inside" | "colliding" | "outside" | "below";

function boxState(box: THREE.Box3, volume: PrintVolume): PrintState {
  if (box.max.z <= -EPSILON) return "below";
  if (volume.type !== 0) return "inside";
  const [minX, minY, maxX, maxY] = volume.xy;
  const min = new THREE.Vector3(
    Math.max(box.min.x, minX),
    Math.max(box.min.y, minY),
    Math.max(Math.max(box.min.z, 0), volume.z[0]),
  );
  const max = new THREE.Vector3(Math.min(box.max.x, maxX), Math.min(box.max.y, maxY), Math.min(box.max.z, volume.z[1]));
  const intersects = min.x <= max.x && min.y <= max.y && min.z <= max.z;
  if (!intersects) return "outside";
  const inside =
    box.min.x >= minX && box.max.x <= maxX && box.min.y >= minY && box.max.y <= maxY && box.max.z <= volume.z[1];
  return inside ? "inside" : "colliding";
}

/** `GLVolumeCollection::check_outside_state` (`3DScene.cpp:1442-1665`): marks the volumes darkened outside the bed. */
export function updatePrintVolume(
  models: THREE.Group,
  shape: BedShape,
  origin: readonly [number, number],
  materials: ModelMaterials,
) {
  const volume = printVolumeFromBed(shape, origin);
  materials.setPrintVolume(volume);
  models.updateMatrixWorld(true);
  for (const group of models.children) {
    const entries: { mesh: THREE.Mesh; state: PrintState }[] = [];
    for (const child of group.children) {
      if (!(child instanceof THREE.Mesh) || child.name === "paint-overlay" || child.name === "silhouette") continue;
      if (child.userData.volumeType !== "ModelPart") continue;
      const geometry = child.geometry as THREE.BufferGeometry;
      if (!geometry.boundingBox) geometry.computeBoundingBox();
      const box = geometry.boundingBox!.clone().applyMatrix4(child.matrixWorld);
      entries.push({ mesh: child, state: boxState(box, volume) });
    }
    const hasInside = entries.some(({ state }) => state === "inside");
    const hasOutside = entries.some(({ state }) => state === "outside");
    const instancePartly = entries.some(({ state }) => state === "colliding") || (hasInside && hasOutside);
    for (const { mesh, state } of entries)
      mesh.userData.partlyInside = state !== "below" && (state === "colliding" || instancePartly);
  }
}

/** Color Painting's states: NONE, then filaments 1 to `EnforcerBlockerType::ExtruderMax` (32). */
const PAINT_STATES = [...Array(33).keys()];

/**
 * Assigns each model mesh its geometry and material for the current selection and filament palette. A painted part
 * draws its leaves per state, NONE in the part's filament and state n in filament n, or filament 1 when there is no
 * filament n (GLVolume::simple_render, 3DScene.cpp:708-790).
 */
export function applySelectionMaterials(
  models: THREE.Group,
  materials: ModelMaterials,
  selection: readonly FilamentSelection[],
  objectId: number | null,
  layerHeight?: THREE.Material,
  painted?: PaintedVolumes,
) {
  models.traverse((node) => {
    if (!(node instanceof THREE.Mesh) || node.name === "paint-overlay" || node.name === "silhouette") return;
    const instance = (node.parent?.userData.ref as InstanceRef | undefined)?.instance ?? 0;
    const selected = selection.some(
      (target) =>
        target.object === node.userData.objectId &&
        (target.volume === undefined || target.volume === node.userData.volumeId) &&
        (target.instance === undefined || target.instance === instance),
    );
    const type = node.userData.volumeType as VolumeType;
    const filament = node.userData.filament as number;
    const paint = type === "ModelPart" ? painted?.geometry(node) : undefined;
    // The base mesh stays for picking and the unpainted faces; painted leaves draw as an overlay mesh.
    let overlay = node.children.find((child) => child.name === "paint-overlay") as THREE.Mesh | undefined;
    if (paint) {
      if (!overlay) {
        overlay = new THREE.Mesh(paint, materials.get(type, selected, filament));
        overlay.name = "paint-overlay";
        overlay.matrixAutoUpdate = false;
        overlay.renderOrder = 2;
        overlay.raycast = () => {};
        materials.bind(overlay, node);
        node.add(overlay);
      }
      overlay.geometry = paint;
      overlay.material =
        painted?.active === "color"
          ? PAINT_STATES.map((state) => materials.get(type, selected, state || filament))
          : [
              materials.get(type, selected, filament),
              materials.get("SupportEnforcer", selected, 1),
              materials.get("SupportBlocker", selected, 2),
            ];
      overlay.visible = true;
    } else if (overlay) {
      overlay.visible = false;
    }
    node.material =
      node.userData.objectId === objectId && type === "ModelPart" && layerHeight
        ? layerHeight
        : materials.get(type, selected, filament);
    let silhouette = node.children.find((child) => child.name === "silhouette") as THREE.Mesh | undefined;
    const outlined = selected && type === "ModelPart" && !layerHeight;
    if (outlined) {
      if (!silhouette) {
        silhouette = new THREE.Mesh(node.geometry, materials.outline(filament));
        silhouette.name = "silhouette";
        silhouette.matrixAutoUpdate = false;
        silhouette.renderOrder = 0;
        silhouette.raycast = () => {};
        node.add(silhouette);
      }
      silhouette.material = materials.outline(filament);
      silhouette.visible = true;
    } else if (silhouette) {
      silhouette.visible = false;
    }
  });
}
