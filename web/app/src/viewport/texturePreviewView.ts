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
  #previewMaterial: THREE.MeshStandardMaterial | null = null;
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
    this.#previewMaterial?.dispose();
    this.#previewMaterial = null;
  }

  #apply() {
    this.#clear();
    const objectId = this.#object;
    if (objectId === null) return;
    if (this.#view === "normal" && this.#preview && this.#preview.parts.length > 0) {
      const preview = this.#preview;
      const material = new THREE.MeshStandardMaterial({
        color: 0xffffff,
        vertexColors: true,
        roughness: 0.75,
        metalness: 0.05,
        flatShading: true,
        side: THREE.DoubleSide,
      });
      this.#previewMaterial = material;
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
          const positions = new Float32Array(part.indices.length * 9);
          const colors = new Float32Array(part.indices.length * 9);
          for (let index = 0; index < part.indices.length; index += 1) {
            const entry = part.colors[index] ?? 0;
            const rgb = entry > 0 && entry <= preview.palette.length ? preview.palette[entry - 1]! : [0.8, 0.8, 0.8];
            const linear = new THREE.Color().setRGB(rgb[0], rgb[1], rgb[2], THREE.SRGBColorSpace);
            const triangle = part.indices[index]!;
            for (let corner = 0; corner < 3; corner += 1) {
              const vertex = part.vertices[triangle[corner]!]!;
              const offset = index * 9 + corner * 3;
              positions[offset] = vertex[0];
              positions[offset + 1] = vertex[1];
              positions[offset + 2] = vertex[2];
              colors[offset] = linear.r;
              colors[offset + 1] = linear.g;
              colors[offset + 2] = linear.b;
            }
          }
          const geometry = new THREE.BufferGeometry();
          geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
          geometry.setAttribute("color", new THREE.BufferAttribute(colors, 3));
          const mesh = new THREE.Mesh(geometry, material);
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
