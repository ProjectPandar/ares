import * as THREE from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import type { PrimeTowerPreview } from "@ares-slicer/wasm";

/** `GLVolumeCollection::load_wipe_tower_preview` (3DScene.cpp:988-1053). */
export class PrimeTowers extends THREE.Group {
  set(towers: PrimeTowerPreview[], material: (filament: number) => THREE.Material) {
    for (const child of this.children) {
      if (!(child instanceof THREE.Mesh)) continue;
      child.geometry.dispose();
      for (const item of Array.isArray(child.material) ? child.material : [child.material]) item.dispose();
    }
    this.clear();
    for (const {
      position,
      rotation,
      size: [width, depth, height],
      filaments,
      brim,
    } of towers) {
      // GLVolumeCollection::render keeps writing depth and culls back faces in its transparent pass (3DScene.cpp:1225-1236).
      const translucent = (filament: number) =>
        Object.assign(material(filament).clone(), {
          opacity: 0.66,
          transparent: true,
          depthWrite: true,
          side: THREE.FrontSide,
        });
      const slab = depth / filaments.length;
      const parts: THREE.BufferGeometry[] = filaments.map((_, index) => {
        const box = new THREE.BoxGeometry(width, slab, height);
        box.translate(width / 2, slab * (index + 0.5), height / 2);
        return box.toNonIndexed();
      });
      const materials = filaments.map(translucent);
      if (brim) {
        const outline = new THREE.Shape(brim.map(([x, y]) => new THREE.Vector2(x, y)));
        parts.push(new THREE.ExtrudeGeometry(outline, { depth: 0.2, bevelEnabled: false }));
        materials.push(translucent(filaments[0]));
      }
      // GLWipeTowerVolume::render (3DScene.cpp:844-868): slabs in filament order, the brim last, every pixel blended once.
      const tower = new THREE.Mesh(mergeGeometries(parts, true), materials);
      tower.position.set(position[0], position[1], 0);
      tower.rotation.z = THREE.MathUtils.degToRad(rotation);
      this.add(tower);
    }
  }
}
