import type { Scene, ScenePrintVolume, VolumeType } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { FilamentSelection } from "../state/filamentAssignment";
import type { InstanceRef } from "./instanceDrag";
import type { PaintedVolumes } from "./paintedVolumes";
import { xrayMaterial } from "./xray";
import {
  gouraudMaterial,
  hexToRgba,
  NO_PRINT_VOLUME,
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
const NEUTRAL: Rgba = [0.8, 0.8, 0.8, 1];

/** How the edited instance is drawn (GLCanvas3D.cpp:2165-2187). */
export type EditedColour = "neutral" | "native";

/**
 * The instance materials, one per volume type and selection state, built on first use and kept for the
 * context's life (`sharedGl`): the objects draw with the shader GLCanvas3D::_render_objects looks up by name
 * (GLCanvas3D.cpp:9677-9679), which GLShadersManager::init compiles once (GLShadersManager.cpp:22).
 */
export class ModelMaterials {
  readonly #materials = new Map<string, THREE.ShaderMaterial>();
  readonly #xray = new Map<string, THREE.ShaderMaterial>();
  #filaments: number[] = [];
  #xrayEnabled = false;
  #slopeNormalZ: number | null = null;
  #printVolume: PrintVolume = NO_PRINT_VOLUME;
  #viewClip: THREE.Plane | null = null;
  #bedClip: THREE.Plane | null = null;
  #clippingPlanes: THREE.Plane[] = [];
  #cutPlane: { normal: [number, number, number]; offset: number } | null = null;
  #edited: EditedColour | null = null;

  setClippingPlane(plane: THREE.Plane | null, source: "view" | "bed" = "view") {
    if (source === "bed") this.#bedClip = plane;
    else this.#viewClip = plane;
    this.#clippingPlanes = this.#viewClip ? [this.#viewClip] : [];
    for (const material of [...this.#materials.values(), ...this.#xray.values()]) {
      material.clippingPlanes = this.#clippingPlanes;
      if (material.uniforms?.uBedClip) material.uniforms.uBedClip.value = this.#bedClip !== null;
      material.needsUpdate = true;
    }
  }

  /** `GLCanvas3D::toggle_model_objects_visibility`: neutral or native, without selection brightening. */
  setEdited(colour: EditedColour | null) {
    this.#edited = colour;
  }

  get(type: VolumeType, selected: boolean, slot: number) {
    const hex = this.#filaments[slot - 1] ?? this.#filaments[0] ?? parseHex(FALLBACK, FALLBACK);
    const own = type === "ModelPart" ? hexToRgba(hex) : VOLUME_STYLE[type];
    const color =
      this.#edited === null
        ? renderColor(own, selected)
        : this.#edited === "neutral" && type === "ModelPart"
          ? NEUTRAL
          : own;
    const key = `${type}:${selected}:${type === "ModelPart" ? slot : 0}:${this.#edited ?? ""}`;
    const kept = this.#materials.get(key);
    if (kept) {
      kept.uniforms.uniformColor.value.set(...color);
      return kept;
    }
    const material = gouraudMaterial(color, color[3] < 1);
    material.clippingPlanes = this.#clippingPlanes;
    if (material.uniforms.uBedClip) material.uniforms.uBedClip.value = this.#bedClip !== null;
    this.#applyPrintVolume(material);
    this.#applyCutPlane(material);
    this.#materials.set(key, material);
    return material;
  }

  setXray(enabled: boolean) {
    this.#xrayEnabled = enabled;
  }

  get xrayEnabled() {
    return this.#xrayEnabled;
  }

  xray(type: VolumeType, selected: boolean, slot: number) {
    const hex = this.#filaments[slot - 1] ?? this.#filaments[0] ?? parseHex(FALLBACK, FALLBACK);
    const base = type === "ModelPart" ? hexToRgba(hex) : VOLUME_STYLE[type];
    const color = renderColor(base, selected);
    const key = `${type}:${selected}:${type === "ModelPart" ? slot : 0}`;
    const kept = this.#xray.get(key);
    if (kept) {
      kept.uniforms.uniformColor.value.set(...color);
      kept.clippingPlanes = this.#clippingPlanes;
      return kept;
    }
    const material = xrayMaterial(color);
    material.clippingPlanes = this.#clippingPlanes;
    this.#xray.set(key, material);
    return material;
  }

  setFilaments(colours: readonly string[]) {
    this.#filaments = colours.map((colour) => parseHex(colour, FALLBACK));
  }

  /** `slope.normal_z`; null turns the overhang highlight off. */
  setSlopeNormalZ(normalZ: number | null) {
    this.#slopeNormalZ = normalZ;
  }

  setPrintVolume(volume: PrintVolume) {
    this.#printVolume = volume;
    for (const material of this.#materials.values()) this.#applyPrintVolume(material);
  }

  setCutPlane(plane: { normal: [number, number, number]; offset: number } | null) {
    this.#cutPlane = plane;
    for (const material of this.#materials.values()) this.#applyCutPlane(material);
  }

  #applyCutPlane(material: THREE.ShaderMaterial) {
    material.uniforms.uUseCutColours.value = this.#cutPlane !== null;
    if (this.#cutPlane) material.uniforms.uCutPlane.value.set(...this.#cutPlane.normal, this.#cutPlane.offset);
  }

  #applyPrintVolume(material: THREE.ShaderMaterial) {
    material.uniforms.printVolumeType.value = this.#printVolume.type;
    material.uniforms.printVolumeXY.value.set(...this.#printVolume.xy);
    material.uniforms.printVolumeZ.value.set(...this.#printVolume.z);
    material.uniforms.extruderPrintableHeights.value.set(
      this.#printVolume.heights ? 2 : 0,
      this.#printVolume.heights?.[0] ?? 0,
      this.#printVolume.heights?.[1] ?? 0,
    );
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
        if (uniforms.slopeActive) uniforms.slopeActive.value = this.#slopeNormalZ !== null && isModelPart;
        if (uniforms.slopeNormalZ) uniforms.slopeNormalZ.value = this.#slopeNormalZ ?? -1;
        if (uniforms.printVolumeEnabled)
          uniforms.printVolumeEnabled.value = Boolean(owner.userData.partlyInside) && isModelPart;
      }
    };
  }

  /** `InstancesHider::render_cut`: orange for model parts, `color_from_model_volume` otherwise. */
  editedOutlineColour(type: VolumeType): number {
    if (type === "ModelPart") return 0xcc4d00;
    const [r, g, b] = VOLUME_STYLE[type];
    return (Math.round(r * 255) << 16) | (Math.round(g * 255) << 8) | Math.round(b * 255);
  }

  /** The display colour hex values in filament slot order. */
  filamentColors(): readonly number[] {
    return this.#filaments;
  }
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
        mesh.userData.partlyInside = Boolean(instance.partlyInside?.[volumeIndex]);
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
    if (!(node instanceof THREE.Mesh) || node.name === "paint-overlay") return;
    const object = objects.get(node.userData.objectId as number);
    const volume = object?.volumes.find(({ id }) => id === node.userData.volumeId);
    if (volume) {
      const ref = node.parent?.userData.ref as InstanceRef | undefined;
      const instance = object?.instances[ref?.instance ?? 0];
      node.userData.filament = volume.effectiveFilament;
      node.userData.partlyInside = Boolean(instance?.partlyInside?.[node.userData.volumeIndex as number]);
      node.matrix.fromArray(volume.matrix);
      node.updateMatrixWorld(true);
    }
  });
  return true;
}

/** The core's `print_volume` JSON (`GLCanvas3D.cpp:9719-9745`) for the shader uniforms. */
export function printVolumeFromScene(volume: ScenePrintVolume | undefined): PrintVolume {
  if (!volume) return NO_PRINT_VOLUME;
  return { type: volume.type, xy: volume.xyData, z: volume.zData, heights: volume.extruderPrintableHeights ?? null };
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
    if (!(node instanceof THREE.Mesh) || node.name === "paint-overlay" || node.name === "wireframe-overlay") return;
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
      overlay.visible = !materials.xrayEnabled;
    } else if (overlay) {
      overlay.visible = false;
    }
    node.material = materials.xrayEnabled
      ? materials.xray(type, selected, filament)
      : node.userData.objectId === objectId && type === "ModelPart" && layerHeight
        ? layerHeight
        : materials.get(type, selected, filament);
  });
}
