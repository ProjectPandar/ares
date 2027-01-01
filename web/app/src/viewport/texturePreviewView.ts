import type { TexturePreview } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { PaintedVolumes } from "./paintedVolumes";
import { createTextureFastMaterial, type TextureFastLayer, type TextureFastMaterial } from "./textureFastPreview";

/** Draws the Normal preview mesh or the Fast material patch, hiding the parts it stands in for. */
export class TexturePreviewView {
  #preview: TexturePreview | null = null;
  #view: "normal" | "fast" = "normal";
  #object: number | null = null;
  #fastMaterial: TextureFastMaterial | null = null;
  #previewMaterials: THREE.Material[] = [];
  #meshes: THREE.Mesh[] = [];
  #hidden: THREE.Object3D[] = [];

  constructor(
    readonly models: THREE.Group,
    readonly painted: PaintedVolumes,
  ) {}

  set(preview: TexturePreview | null, view: "normal" | "fast", objectId: number | null, fast: TextureFastLayer | null) {
    this.#preview = preview;
    this.#view = view;
    this.#object = objectId;
    this.#fastMaterial?.dispose();
    this.#fastMaterial = null;
    if (view === "fast" && fast?.layer) this.#fastMaterial = createTextureFastMaterial(fast);
    this.#apply();
  }

  refresh() {
    if (this.#view === "fast" && this.#fastMaterial) this.#apply();
    else this.#reapplyVisibility();
  }

  sceneChanged() {
    this.#meshes = [];
    this.#hidden = [];
    this.#apply();
  }

  dispose() {
    this.#clear();
    this.#fastMaterial?.dispose();
  }

  #reapplyVisibility() {
    for (const hidden of this.#hidden) hidden.visible = false;
  }

  #clear() {
    for (const mesh of this.#meshes) {
      mesh.parent?.remove(mesh);
      mesh.geometry.dispose();
    }
    this.#meshes = [];
    for (const hidden of this.#hidden) hidden.visible = true;
    this.#hidden = [];
    for (const material of this.#previewMaterials) material.dispose();
    this.#previewMaterials = [];
  }

  #normalMaterials(preview: TexturePreview): THREE.Material[] {
    const count = preview.palette.length / 3;
    const materials: THREE.Material[] = [];
    for (let entry = 0; entry <= count; entry += 1) {
      const rgb = entry === 0 ? [0.8, 0.8, 0.8] : Array.from(preview.palette.subarray((entry - 1) * 3, entry * 3));
      const material = new THREE.MeshStandardMaterial({
        color: new THREE.Color().setRGB(rgb[0]!, rgb[1]!, rgb[2]!, THREE.SRGBColorSpace),
        roughness: 0.75,
        metalness: 0.05,
        flatShading: true,
        side: THREE.DoubleSide,
      });
      materials.push(material);
    }
    this.#previewMaterials = materials;
    return materials;
  }

  #apply() {
    this.#clear();
    const objectId = this.#object;
    if (objectId === null) return;
    if (this.#view === "normal" && this.#preview && this.#preview.parts.length > 0) {
      const preview = this.#preview;
      const materials = this.#normalMaterials(preview);
      for (const group of this.models.children) {
        if (group.userData.objectId !== objectId) continue;
        for (const part of preview.parts) {
          const base = group.children.find(
            (child): child is THREE.Mesh =>
              child instanceof THREE.Mesh &&
              child.userData.volumeType === "ModelPart" &&
              child.userData.volumeId === part.volume,
          );
          if (!base) continue;
          const geometry = new THREE.BufferGeometry();
          geometry.setAttribute("position", new THREE.BufferAttribute(part.vertices, 3));
          geometry.setIndex(new THREE.BufferAttribute(part.indices, 1));
          for (let run = 0; run < part.runs.length; run += 3) {
            const entry = part.runs[run]!;
            geometry.addGroup(part.runs[run + 1]! * 3, part.runs[run + 2]! * 3, entry);
          }
          const mesh = new THREE.Mesh(geometry, part.runs.length > 0 ? materials : materials[0]!);
          mesh.name = "texture-preview";
          mesh.matrixAutoUpdate = false;
          mesh.matrix.copy(base.matrix);
          mesh.raycast = () => {};
          mesh.renderOrder = 1;
          group.add(mesh);
          this.#meshes.push(mesh);
          base.visible = false;
          this.#hidden.push(base);
          const overlay = base.children.find((child) => child.name === "paint-overlay");
          if (overlay) {
            overlay.visible = false;
            this.#hidden.push(overlay);
          }
        }
      }
      return;
    }
    if (this.#view === "fast" && this.#fastMaterial) {
      const fastMaterial = this.#fastMaterial;
      for (const group of this.models.children) {
        if (group.userData.objectId !== objectId) continue;
        for (const base of group.children) {
          if (!(base instanceof THREE.Mesh) || base.userData.volumeType !== "ModelPart") continue;
          const painted = this.painted.geometry(base);
          if (!painted) continue;
          const paintedCount = painted.groups.some((item) => item.materialIndex === 1 && item.count > 0);
          if (!paintedCount) continue;
          const position = painted.getAttribute("position");
          if (!position) continue;
          const weights = new Float32Array(position.count);
          for (const item of painted.groups) {
            if (item.materialIndex !== 1) continue;
            weights.fill(1, item.start, item.start + item.count);
          }
          const geometry = new THREE.BufferGeometry();
          geometry.setAttribute(
            "position",
            new THREE.BufferAttribute(new Float32Array(position.array as ArrayLike<number>), 3),
          );
          geometry.setAttribute("aTextureWeight", new THREE.BufferAttribute(weights, 1));
          const mesh = new THREE.Mesh(geometry, fastMaterial.material);
          mesh.name = "texture-fast";
          mesh.matrixAutoUpdate = false;
          mesh.matrix.copy(base.matrix);
          mesh.raycast = () => {};
          mesh.renderOrder = 1;
          mesh.onBeforeRender = () => fastMaterial.update(mesh);
          group.add(mesh);
          this.#meshes.push(mesh);
          base.visible = false;
          this.#hidden.push(base);
          const overlay = base.children.find((child) => child.name === "paint-overlay");
          if (overlay) {
            overlay.visible = false;
            this.#hidden.push(overlay);
          }
        }
      }
    }
  }
}
