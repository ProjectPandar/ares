import * as THREE from "three";
import { bedModelOffset, type BedModelAsset } from "./bedModel";
import type { BedTextureAsset } from "./bedTexture";
import { disposeGeometries } from "./dispose";
import type { PlateMaterials } from "./bed";
import type { BedShape } from "./bedShape";

/** Bed3D model and PartPlate logo/texture groups; Viewport only forwards to this class. */
export class BedScene {
  readonly modelGroup = new THREE.Group();
  readonly textureGroup = new THREE.Group();
  #model: { asset: BedModelAsset; mesh: THREE.Mesh } | null = null;
  #texture: BedTextureAsset | null = null;
  #shape: BedShape;
  #origin: readonly [number, number] = [0, 0];

  constructor(
    readonly materials: PlateMaterials,
    shape: BedShape,
  ) {
    this.#shape = shape;
  }

  /** The selected printer's bed STL (`Bed3D::render_model`); null keeps the flat default bed. */
  setModel(asset: BedModelAsset | null) {
    if (asset?.key === this.#model?.asset.key) return;
    if (this.#model) {
      this.modelGroup.remove(this.#model.mesh);
      this.#model.asset.geometry.dispose();
      this.#model = null;
    }
    if (asset) {
      const mesh = new THREE.Mesh(asset.geometry, this.materials.model);
      mesh.userData.bedModel = true;
      mesh.renderOrder = -200;
      this.#model = { asset, mesh };
      this.modelGroup.add(mesh);
    }
    this.#placeModel();
  }

  /** The selected plate logo or BBL bed-type/cali textures (`PartPlate::render_logo`). */
  setTexture(asset: BedTextureAsset | null) {
    if (asset?.key === this.#texture?.key) return;
    if (this.#texture) for (const texture of texturesOf(this.#texture)) texture.dispose();
    this.#texture = asset;
    this.#rebuildTexture();
  }

  /** Moves the model/texture to the current plate; a rebuild keeps the uploaded textures. */
  place(shape: BedShape, origins: readonly (readonly [number, number])[], current: number) {
    this.#shape = shape;
    this.#origin = origins[current] ?? [0, 0];
    this.#placeModel();
    this.#rebuildTexture();
  }

  sync(lookingDown: boolean) {
    if (this.#model) this.#model.mesh.visible = lookingDown;
    this.textureGroup.visible = lookingDown && this.#texture !== null;
  }

  get hasModel() {
    return this.#model !== null;
  }

  dispose() {
    if (this.#model) this.#model.asset.geometry.dispose();
    disposeGeometries(this.modelGroup);
    disposeGeometries(this.textureGroup);
    for (const child of this.textureGroup.children) {
      if (child instanceof THREE.Mesh) (child.material as THREE.MeshBasicMaterial).dispose();
    }
    if (this.#texture) for (const texture of texturesOf(this.#texture)) texture.dispose();
  }

  #placeModel() {
    if (!this.#model) return;
    const offset = bedModelOffset(this.#shape.polygon, this.#model.asset.file);
    this.#model.mesh.position.set(offset[0], offset[1], offset[2]);
  }

  #rebuildTexture() {
    disposeGeometries(this.textureGroup);
    for (const child of [...this.textureGroup.children]) {
      if (child instanceof THREE.Mesh) (child.material as THREE.MeshBasicMaterial).dispose();
    }
    this.textureGroup.clear();
    this.textureGroup.position.set(this.#origin[0], this.#origin[1], 0);
    const asset = this.#texture;
    if (!asset) return;
    const material = (texture: THREE.Texture) =>
      new THREE.MeshBasicMaterial({ map: texture, transparent: true, depthWrite: false, side: THREE.DoubleSide });
    if (asset.kind === "logo") {
      const geometry = new THREE.ShapeGeometry(
        new THREE.Shape(this.#shape.polygon.map(([x, y]) => new THREE.Vector2(x, y))),
      );
      const position = geometry.getAttribute("position");
      const xs = this.#shape.polygon.map(([x]) => x);
      const ys = this.#shape.polygon.map(([, y]) => y);
      const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
      const uv = new Float32Array(position.count * 2);
      for (let index = 0; index < position.count; index++) {
        uv[index * 2] = (position.getX(index) - minX) / (maxX - minX || 1);
        uv[index * 2 + 1] = (position.getY(index) - minY) / (maxY - minY || 1);
      }
      geometry.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
      const mesh = new THREE.Mesh(geometry, material(asset.texture));
      mesh.position.z = -0.02;
      mesh.renderOrder = -1;
      this.textureGroup.add(mesh);
      return;
    }
    for (const part of asset.parts) {
      const mesh = new THREE.Mesh(new THREE.PlaneGeometry(part.w, part.h), material(part.texture));
      mesh.position.set(part.x + part.w / 2, part.y + part.h / 2, -0.02);
      mesh.renderOrder = -1;
      this.textureGroup.add(mesh);
    }
  }
}

function texturesOf(asset: BedTextureAsset): THREE.Texture[] {
  return asset.kind === "logo" ? [asset.texture] : asset.parts.map(({ texture }) => texture);
}
